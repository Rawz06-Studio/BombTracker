//! WebAssembly entry point exposed to the TypeScript renderer.
//!
//! Layer 4 of the Clean Architecture (docs/03-rules.md §2.3). The API stays
//! small on purpose (docs/06-architecture.md §4.1): load packs, read the view,
//! send inputs, save and restore. Every type crossing the boundary has
//! generated TypeScript types.

pub mod dto;
mod hints;
mod preset_file;
mod room;
mod save;
mod settings;
pub mod store;

use crate::dto::{
    BindInput, DiagnosticSeverity, DiagnosticView, EdgeName, HintCatalogResult, HintCatalogView,
    InputEvent, JoinModeName, KeyInput, LayoutChoiceView, LayoutChoicesResult, LoadResult,
    OpenRoomView, OpenRoomsResult, PackFilesInput, PackLayoutsView, PackStatusResult,
    PackStatusView, PresetView, PresetsResult, RecentSessionView, RecentSessions, RefusalName,
    RememberResult, RoomResult, RoomStatusName, RoomView, SessionSave, SettingsSave,
    ShortcutListResult, ShortcutName, ShortcutResult, ViewResult, WindowPlaceView,
};
use crate::hints::HintParts;
use crate::room::{Room, RoomStatus, read_room_list, room_list_request};
use tracker_application::compose::compose;
use tracker_application::library::{Library, ThemedLayout};
use tracker_application::recent::{RecentSession, Remembered, forget, remember, session_title};
use tracker_application::session::Session;
use tracker_application::settings::Settings;
use tracker_application::zoom::Zoom;
use tracker_domain::composition::{Composition, Edge, Preset};
use tracker_domain::game::Game;
use tracker_domain::hint::{Hint, HintSlot};
use tracker_domain::id::{Identifier, ItemId, LayoutId};
use tracker_domain::layout::Action;
use tracker_domain::theme::Theme;
use tracker_pack::diagnostic::{Diagnostic, Location, Severity};
use tracker_pack::files::PackFiles;
use tracker_pack::pack::{LoadedPack, PackReport, read_pack_with};
use tracker_protocol::message::{JoinMode, Refusal};
use tracker_view::tree::ActionName;
use tracker_view::{build_view, image_ref};
use tsify::{Ts, Tsify};
use wasm_bindgen::JsError;
use wasm_bindgen::prelude::wasm_bindgen;

/// The version of the engine, as `x.y.build` (docs/03-rules.md §7.1).
#[wasm_bindgen(js_name = engineVersion)]
pub fn engine_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// The recent sessions once `saved` was saved: it comes first, and the
/// oldest sessions are forgotten (docs/07-interface.md §3.1).
#[wasm_bindgen(js_name = rememberSession)]
pub fn remember_session(
    recent: Ts<RecentSessions>,
    saved: Ts<RecentSessionView>,
) -> Result<Ts<RememberResult>, JsError> {
    let recent: RecentSessions = recent.to_rust().map_err(js_error)?;
    let saved: RecentSessionView = saved.to_rust().map_err(js_error)?;
    let remembered: Remembered = remember(
        recent.sessions.into_iter().map(recent_session).collect(),
        recent_session(saved),
    );
    RememberResult {
        sessions: remembered.sessions.into_iter().map(recent_view).collect(),
        forgotten: remembered.forgotten,
    }
    .into_ts()
    .map_err(js_error)
}

/// The recent sessions without the session `id`.
#[wasm_bindgen(js_name = forgetSession)]
pub fn forget_session(recent: Ts<RecentSessions>, id: &str) -> Result<Ts<RecentSessions>, JsError> {
    let recent: RecentSessions = recent.to_rust().map_err(js_error)?;
    let sessions: Vec<RecentSession> = forget(
        recent.sessions.into_iter().map(recent_session).collect(),
        id,
    );
    RecentSessions {
        sessions: sessions.into_iter().map(recent_view).collect(),
    }
    .into_ts()
    .map_err(js_error)
}

fn recent_session(view: RecentSessionView) -> RecentSession {
    RecentSession {
        id: view.id,
        title: view.title,
        room: view.room,
        saved_at: view.saved_at,
        window: view.window.map(settings::window_place),
    }
}

fn recent_view(session: RecentSession) -> RecentSessionView {
    RecentSessionView {
        id: session.id,
        title: session.title,
        room: session.room,
        saved_at: session.saved_at,
        window: session.window.map(settings::window_view),
    }
}

/// The engine, as the renderer sees it.
#[wasm_bindgen]
pub struct Engine {
    /// The loaded packs, in the order they were loaded.
    packs: Vec<LoadedPack>,
    session: Option<Session>,
    /// The room joined, if any.
    room: Option<Room>,
    settings: Settings,
    /// How the last reading of every pack folder went.
    statuses: Vec<PackStatusView>,
}

fn js_error(error: impl std::fmt::Display) -> JsError {
    JsError::new(&error.to_string())
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Engine {
        Engine {
            packs: Vec::new(),
            session: None,
            room: None,
            settings: Settings::standard(),
            statuses: Vec::new(),
        }
    }

    /// Reads the pack of the folder `folder` and adds it to the loaded packs,
    /// replacing an earlier version of it. On errors, the earlier version stays.
    #[wasm_bindgen(js_name = loadPack)]
    pub fn load_pack(
        &mut self,
        folder: &str,
        files: Ts<PackFilesInput>,
    ) -> Result<Ts<LoadResult>, JsError> {
        let input: PackFilesInput = files.to_rust().map_err(js_error)?;
        let read_files: PackFiles = pack_files(input);
        // The packs it requires are among those already loaded (docs/05 §3).
        let report: PackReport = read_pack_with(&read_files, &self.packs);
        let about: Option<LoadedPack> = report.pack.clone();
        let mut diagnostics: Vec<DiagnosticView> = report
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic_view(diagnostic, &read_files))
            .collect();
        let result: LoadResult = match report.pack {
            Some(pack) => {
                let pack_name: String = pack.name.clone();
                match self.add_pack(pack) {
                    Ok(()) => LoadResult {
                        ok: true,
                        pack_name: Some(pack_name),
                        diagnostics,
                    },
                    Err(message) => {
                        diagnostics.push(error_view(message));
                        LoadResult {
                            ok: false,
                            pack_name: Some(pack_name),
                            diagnostics,
                        }
                    }
                }
            }
            None => LoadResult {
                ok: false,
                pack_name: None,
                diagnostics,
            },
        };
        self.remember_status(folder, about.as_ref(), &result);
        result.into_ts().map_err(js_error)
    }

    /// Every pack folder read and how its last reading went.
    #[wasm_bindgen(js_name = packStatuses)]
    pub fn pack_statuses(&self) -> Result<Ts<PackStatusResult>, JsError> {
        PackStatusResult {
            packs: self.statuses.clone(),
        }
        .into_ts()
        .map_err(js_error)
    }

    /// The current view, or nothing while no pack is open.
    pub fn view(&self) -> Result<Ts<ViewResult>, JsError> {
        let tree = self.session.as_ref().map(build_view);
        ViewResult { tree }.into_ts().map_err(js_error)
    }

    /// Applies an input from the renderer.
    pub fn input(&mut self, event: Ts<InputEvent>) -> Result<(), JsError> {
        let event: InputEvent = event.to_rust().map_err(js_error)?;
        let Some(session) = self.session.as_mut() else {
            return Err(JsError::new("no pack is open"));
        };
        let applied: Result<(), JsError> = apply_input(session, event);
        self.sync_room();
        applied
    }

    /// The session as it should be saved.
    #[wasm_bindgen(js_name = saveSession)]
    pub fn save_session(&self) -> Result<Option<Ts<SessionSave>>, JsError> {
        match &self.session {
            Some(session) => save::save(session).into_ts().map(Some).map_err(js_error),
            None => Ok(None),
        }
    }

    /// Opens a saved session in place of the one on screen, once its packs
    /// are loaded. What no longer exists in the packs is skipped.
    #[wasm_bindgen(js_name = restoreSession)]
    pub fn restore_session(&mut self, saved: Ts<SessionSave>) -> Result<(), JsError> {
        let saved: SessionSave = saved.to_rust().map_err(js_error)?;
        let composition: Composition = match save::composition(&saved) {
            Some(composition) => composition,
            None => self.first_composition(),
        };
        let mut session: Session = self.fresh_session(composition)?;
        let states: save::SavedStates = save::states(&saved, session.tracker());
        session.restore(states.items, states.notes, states.hints);
        session.set_zoom(save::zoom(&saved));
        self.session = Some(session);
        self.sync_room();
        Ok(())
    }

    /// Every preset of the loaded packs, for the home screen.
    pub fn presets(&self) -> Result<Ts<PresetsResult>, JsError> {
        let presets: Vec<PresetView> = self
            .packs
            .iter()
            .flat_map(|pack| {
                pack.presets.iter().map(|preset| PresetView {
                    id: preset.id.to_string(),
                    name: preset.name.clone(),
                    pack_name: pack.name.clone(),
                    illustration: pack.illustration.as_ref().map(image_ref),
                    layouts: preset
                        .composition
                        .layouts()
                        .into_iter()
                        .map(ToString::to_string)
                        .collect(),
                })
            })
            .collect();
        PresetsResult { presets }.into_ts().map_err(js_error)
    }

    /// Opens a new session showing the preset `id`, every item at its start.
    #[wasm_bindgen(js_name = startPreset)]
    pub fn start_preset(&mut self, id: &str) -> Result<(), JsError> {
        let composition: Composition = self.preset_composition(id)?.clone();
        self.session = Some(self.fresh_session(composition)?);
        self.sync_room();
        Ok(())
    }

    /// Every layout of the loaded packs, for the composition screen.
    #[wasm_bindgen(js_name = layoutChoices)]
    pub fn layout_choices(&self) -> Result<Ts<LayoutChoicesResult>, JsError> {
        let packs: Vec<PackLayoutsView> = self
            .packs
            .iter()
            .map(|pack| PackLayoutsView {
                pack_name: pack.name.clone(),
                layouts: pack
                    .layouts
                    .iter()
                    .map(|layout| LayoutChoiceView {
                        id: layout.id.to_string(),
                        name: layout.name.clone(),
                    })
                    .collect(),
            })
            .collect();
        LayoutChoicesResult { packs }.into_ts().map_err(js_error)
    }

    /// Opens a new session showing the `layouts` ticked on the composition
    /// screen, arranged like the preset `preset` when there is one.
    #[wasm_bindgen(js_name = startComposition)]
    pub fn start_composition(
        &mut self,
        preset: Option<String>,
        layouts: Vec<String>,
    ) -> Result<(), JsError> {
        let composition: Composition = self.chosen_composition(preset, layouts)?;
        self.session = Some(self.fresh_session(composition)?);
        self.sync_room();
        Ok(())
    }

    /// The preset file of what the composition screen shows.
    #[wasm_bindgen(js_name = chosenPresetFile)]
    pub fn chosen_preset_file(
        &self,
        name: &str,
        preset: Option<String>,
        layouts: Vec<String>,
    ) -> Result<String, JsError> {
        let composition: Composition = self.chosen_composition(preset, layouts)?;
        Ok(preset_file::preset_yaml(name, &composition))
    }

    /// Opens a new session with the first preset of the first pack.
    #[wasm_bindgen(js_name = startDefault)]
    pub fn start_default(&mut self) -> Result<(), JsError> {
        let composition: Composition = self.first_composition();
        self.session = Some(self.fresh_session(composition)?);
        self.sync_room();
        Ok(())
    }

    /// The title of the session on screen, for the recent sessions.
    #[wasm_bindgen(js_name = sessionTitle)]
    pub fn session_title(&self) -> Option<String> {
        self.session
            .as_ref()
            .map(|session| session_title(session.library(), session.composition()))
    }

    /// The shortcut of a key (docs/07-interface.md §4).
    pub fn shortcut(&self, key: Ts<KeyInput>) -> Result<Ts<ShortcutResult>, JsError> {
        let key: KeyInput = key.to_rust().map_err(js_error)?;
        let shortcut: Option<ShortcutName> = self
            .settings
            .bindings
            .shortcut_for(&settings::key_press(key))
            .map(settings::shortcut_name);
        ShortcutResult { shortcut }.into_ts().map_err(js_error)
    }

    /// Puts back the saved settings; what cannot be read keeps its standard value.
    #[wasm_bindgen(js_name = useSettings)]
    pub fn use_settings(&mut self, saved: Ts<SettingsSave>) -> Result<(), JsError> {
        self.settings = settings::settings(saved.to_rust().map_err(js_error)?);
        Ok(())
    }

    /// The settings as they should be saved.
    #[wasm_bindgen(js_name = settingsSave)]
    pub fn settings_save(&self) -> Result<Ts<SettingsSave>, JsError> {
        settings::save(&self.settings).into_ts().map_err(js_error)
    }

    /// Every shortcut with its keys.
    #[wasm_bindgen(js_name = shortcutList)]
    pub fn shortcut_list(&self) -> Result<Ts<ShortcutListResult>, JsError> {
        ShortcutListResult {
            shortcuts: settings::shortcut_list(&self.settings.bindings),
        }
        .into_ts()
        .map_err(js_error)
    }

    /// Gives a shortcut a new key; returns why it was refused, if it was.
    #[wasm_bindgen(js_name = bindShortcut)]
    pub fn bind_shortcut(&mut self, input: Ts<BindInput>) -> Result<Option<String>, JsError> {
        let input: BindInput = input.to_rust().map_err(js_error)?;
        let refused: Option<String> = self
            .settings
            .bindings
            .bind(
                settings::shortcut(input.shortcut),
                &settings::key_press(input.key),
            )
            .err()
            .map(|error| error.to_string());
        Ok(refused)
    }

    /// Every shortcut back to its standard keys.
    #[wasm_bindgen(js_name = resetShortcuts)]
    pub fn reset_shortcuts(&mut self) {
        self.settings.bindings = Settings::standard().bindings;
    }

    /// Whether the desktop window stays above the others.
    #[wasm_bindgen(js_name = setAlwaysOnTop)]
    pub fn set_always_on_top(&mut self, on_top: bool) {
        self.settings.always_on_top = on_top;
    }

    /// Whether the desktop app looks for updates when it starts.
    #[wasm_bindgen(js_name = setCheckUpdates)]
    pub fn set_check_updates(&mut self, check: bool) {
        self.settings.check_updates = check;
    }

    /// Whether the toolbar shows on hover, as well as with Escape.
    #[wasm_bindgen(js_name = setToolbarOnHover)]
    pub fn set_toolbar_on_hover(&mut self, on_hover: bool) {
        self.settings.toolbar_on_hover = on_hover;
    }

    /// Where the player put the tracker window, to open the next tracker there.
    #[wasm_bindgen(js_name = setTrackerWindowPlace)]
    pub fn set_tracker_window_place(&mut self, place: Ts<WindowPlaceView>) -> Result<(), JsError> {
        let place: WindowPlaceView = place.to_rust().map_err(js_error)?;
        self.settings.tracker_window = Some(settings::window_place(place));
        Ok(())
    }

    /// Where the desktop window is now on the home screen, to open it there
    /// next time.
    #[wasm_bindgen(js_name = setWindowPlace)]
    pub fn set_window_place(&mut self, place: Ts<WindowPlaceView>) -> Result<(), JsError> {
        let place: WindowPlaceView = place.to_rust().map_err(js_error)?;
        self.settings.window = Some(settings::window_place(place));
        Ok(())
    }

    /// The name shown in rooms.
    #[wasm_bindgen(js_name = setPlayerName)]
    pub fn set_player_name(&mut self, name: &str) {
        self.settings.set_player_name(name);
    }

    /// The room server; empty for the official one. Returns why the address
    /// was refused, if it was.
    #[wasm_bindgen(js_name = setServer)]
    pub fn set_server(&mut self, address: &str) -> Option<String> {
        self.settings
            .set_server(address)
            .err()
            .map(|error| error.to_string())
    }

    /// The pack store; empty for the official one. Returns why the address
    /// was refused, if it was.
    #[wasm_bindgen(js_name = setStore)]
    pub fn set_store(&mut self, address: &str) -> Option<String> {
        self.settings
            .set_store(address)
            .err()
            .map(|error| error.to_string())
    }

    /// What the hint editor offers for a game.
    #[wasm_bindgen(js_name = hintCatalog)]
    pub fn hint_catalog(&self, game: &str) -> Result<Ts<HintCatalogResult>, JsError> {
        let catalog: Option<HintCatalogView> = self
            .session
            .as_ref()
            .and_then(|session| hints::catalog_view(session, game));
        HintCatalogResult { catalog }.into_ts().map_err(js_error)
    }

    /// Starts joining `room`; the host opens the socket next and calls
    /// `roomOpened` (docs/06-architecture.md §6.2).
    #[wasm_bindgen(js_name = joinRoom)]
    pub fn join_room(
        &mut self,
        room: &str,
        password: Option<String>,
        name: &str,
        mode: Ts<JoinModeName>,
    ) -> Result<(), JsError> {
        let join_mode: JoinMode = match mode.to_rust().map_err(js_error)? {
            JoinModeName::Create => JoinMode::Create,
            JoinModeName::Join => JoinMode::Join,
            JoinModeName::Rejoin => JoinMode::JoinOrCreate,
        };
        self.room = Some(Room::new(
            room.trim().to_string(),
            password.filter(|written| !written.is_empty()),
            name.trim().to_string(),
            env!("CARGO_PKG_VERSION").to_string(),
            join_mode,
        ));
        Ok(())
    }

    /// The messages to send on a fresh socket to list the open rooms
    /// (docs/06-architecture.md §6.3).
    #[wasm_bindgen(js_name = roomListRequest)]
    pub fn room_list_request(&self) -> Vec<String> {
        room_list_request(env!("CARGO_PKG_VERSION"))
    }

    /// The open rooms, if `text` is the server's list.
    #[wasm_bindgen(js_name = readRoomList)]
    pub fn read_room_list(&self, text: &str) -> Result<Ts<OpenRoomsResult>, JsError> {
        let rooms: Option<Vec<OpenRoomView>> = read_room_list(text).map(|rooms| {
            rooms
                .into_iter()
                .map(|room| OpenRoomView {
                    name: room.name,
                    protected: room.protected,
                    participants: room.participants,
                    title: room.title,
                })
                .collect()
        });
        OpenRoomsResult { rooms }.into_ts().map_err(js_error)
    }

    /// Leaves the room; the session stays as it is.
    #[wasm_bindgen(js_name = leaveRoom)]
    pub fn leave_room(&mut self) {
        self.room = None;
    }

    /// The socket of the room is open.
    #[wasm_bindgen(js_name = roomOpened)]
    pub fn room_opened(&mut self) {
        if let Some(room) = self.room.as_mut() {
            room.opened();
        }
    }

    /// The socket of the room dropped.
    #[wasm_bindgen(js_name = roomClosed)]
    pub fn room_closed(&mut self) {
        if let Some(room) = self.room.as_mut() {
            room.closed();
        }
    }

    /// A message from the room server.
    #[wasm_bindgen(js_name = roomReceive)]
    pub fn room_receive(&mut self, text: &str) {
        if let (Some(room), Some(session)) = (self.room.as_mut(), self.session.as_mut()) {
            room.receive(text, session);
        }
    }

    /// The messages the host must send now.
    #[wasm_bindgen(js_name = roomOutbox)]
    pub fn room_outbox(&mut self) -> Vec<String> {
        self.room
            .as_mut()
            .map(Room::take_outbox)
            .unwrap_or_default()
    }

    /// The room joined, for the toolbar.
    #[wasm_bindgen(js_name = roomStatus)]
    pub fn room_status(&self) -> Result<Ts<RoomResult>, JsError> {
        let room: Option<RoomView> = self.room.as_ref().map(room_view);
        RoomResult { room }.into_ts().map_err(js_error)
    }

    /// The composition on screen as a preset file called `name`.
    #[wasm_bindgen(js_name = presetFile)]
    pub fn preset_file(&self, name: &str) -> Option<String> {
        self.session
            .as_ref()
            .map(|session| preset_file::preset_yaml(name, session.composition()))
    }
}

impl Engine {
    /// Keeps how reading `folder` went. A pack that fails keeps the name and
    /// the use of its last valid version.
    fn remember_status(&mut self, folder: &str, pack: Option<&LoadedPack>, result: &LoadResult) {
        let previous: Option<PackStatusView> = self
            .statuses
            .iter()
            .find(|status| status.folder == folder)
            .cloned();
        let count = |severity: DiagnosticSeverity| -> u32 {
            let found: usize = result
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == severity)
                .count();
            u32::try_from(found).unwrap_or(u32::MAX)
        };
        let status: PackStatusView = PackStatusView {
            folder: folder.to_string(),
            name: pack
                .map(|loaded| loaded.name.clone())
                .or_else(|| previous.as_ref().and_then(|status| status.name.clone())),
            version: pack
                .map(|loaded| loaded.version.clone())
                .or_else(|| previous.as_ref().and_then(|status| status.version.clone())),
            authors: match (pack, &previous) {
                (Some(loaded), _) => loaded.authors.clone(),
                (None, Some(status)) => status.authors.clone(),
                (None, None) => Vec::new(),
            },
            description: pack
                .and_then(|loaded| loaded.description.clone())
                .or_else(|| {
                    previous
                        .as_ref()
                        .and_then(|status| status.description.clone())
                }),
            in_use: result.ok || previous.as_ref().is_some_and(|status| status.in_use),
            errors: count(DiagnosticSeverity::Error),
            warnings: count(DiagnosticSeverity::Warning),
            diagnostics: result.diagnostics.clone(),
        };
        match self
            .statuses
            .iter_mut()
            .find(|known| known.folder == folder)
        {
            Some(known) => *known = status,
            None => self.statuses.push(status),
        }
    }

    /// A session of the loaded packs showing `composition`, every item at
    /// its start.
    fn fresh_session(&self, composition: Composition) -> Result<Session, JsError> {
        let library: Library = library_of(&self.packs).map_err(js_error)?;
        Session::open(library, composition).map_err(js_error)
    }

    /// The composition of the composition screen's choices.
    fn chosen_composition(
        &self,
        preset: Option<String>,
        layouts: Vec<String>,
    ) -> Result<Composition, JsError> {
        let start: Option<&Composition> = match preset {
            Some(id) => Some(self.preset_composition(&id)?),
            None => None,
        };
        let chosen: Vec<LayoutId> = layouts
            .iter()
            .map(|layout| LayoutId::parse(layout).map_err(js_error))
            .collect::<Result<Vec<LayoutId>, JsError>>()?;
        Ok(compose(start, &chosen))
    }

    fn preset_composition(&self, id: &str) -> Result<&Composition, JsError> {
        self.packs
            .iter()
            .flat_map(|pack| &pack.presets)
            .find(|preset| preset.id.to_string() == id)
            .map(|preset| &preset.composition)
            .ok_or_else(|| JsError::new(&format!("no preset called {id}")))
    }

    /// What the first pack shows when it opens.
    fn first_composition(&self) -> Composition {
        match self.packs.first() {
            Some(pack) => start_composition(pack),
            None => Composition::empty(),
        }
    }

    /// Sends to the room what changed in the session.
    fn sync_room(&mut self) {
        if let (Some(room), Some(session)) = (self.room.as_mut(), self.session.as_ref()) {
            room.sync(session);
        }
    }

    fn add_pack(&mut self, pack: LoadedPack) -> Result<(), String> {
        let mut packs: Vec<LoadedPack> = self.packs.clone();
        match packs.iter_mut().find(|loaded| loaded.id == pack.id) {
            Some(loaded) => *loaded = pack.clone(),
            None => packs.push(pack.clone()),
        }
        let library: Library = library_of(&packs)?;
        let session: Session = match &self.session {
            Some(previous) => {
                let mut reopened: Session =
                    Session::reopen(previous, library).map_err(|error| error.to_string())?;
                if reopened.composition().layouts().is_empty() {
                    reopened.use_composition(start_composition(&pack));
                }
                reopened
            }
            None => Session::open(library, start_composition(&pack))
                .map_err(|error| error.to_string())?,
        };
        self.packs = packs;
        self.session = Some(session);
        self.sync_room();
        Ok(())
    }
}

fn room_view(room: &Room) -> RoomView {
    let (status, refusal): (RoomStatusName, Option<RefusalName>) = match room.status() {
        RoomStatus::Connecting => (RoomStatusName::Connecting, None),
        RoomStatus::Connected => (RoomStatusName::Connected, None),
        RoomStatus::Reconnecting => (RoomStatusName::Reconnecting, None),
        RoomStatus::Refused(reason) => (RoomStatusName::Refused, Some(refusal_name(reason))),
        RoomStatus::Closed => (RoomStatusName::Closed, None),
    };
    RoomView {
        name: room.name().to_string(),
        status,
        refusal,
        participants: room.participants().to_vec(),
    }
}

fn refusal_name(reason: Refusal) -> RefusalName {
    match reason {
        Refusal::VersionMismatch => RefusalName::VersionMismatch,
        Refusal::WrongPassword => RefusalName::WrongPassword,
        Refusal::TooManyAttempts => RefusalName::TooManyAttempts,
        Refusal::InvalidRoom => RefusalName::InvalidRoom,
        Refusal::ServerFull => RefusalName::ServerFull,
        Refusal::BadMessage => RefusalName::BadMessage,
        Refusal::TooFast => RefusalName::TooFast,
        Refusal::RoomExists => RefusalName::RoomExists,
        Refusal::NoSuchRoom => RefusalName::NoSuchRoom,
    }
}

/// What is shown when a pack opens: its first preset, else its first layout.
fn start_composition(pack: &LoadedPack) -> Composition {
    if let Some(preset) = pack.presets.first() {
        return preset.composition.clone();
    }
    let mut composition: Composition = Composition::empty();
    if let Some(layout) = pack.layouts.first() {
        composition.add(layout.id.clone());
    }
    composition
}

/// Every game, layout and preset of the loaded packs.
fn library_of(packs: &[LoadedPack]) -> Result<Library, String> {
    let mut games: Vec<Game> = Vec::new();
    let mut layouts: Vec<ThemedLayout> = Vec::new();
    let mut presets: Vec<Preset> = Vec::new();
    for pack in packs {
        for game in &pack.games {
            if games.iter().any(|known| known.id == game.id) {
                return Err(format!(
                    "the game {} comes from two packs: only one pack may define it",
                    game.id
                ));
            }
            games.push(game.clone());
        }
        for layout in &pack.layouts {
            let theme: Theme = match &layout.theme {
                Some(name) => pack
                    .themes
                    .get(name)
                    .cloned()
                    .ok_or_else(|| format!("the theme `{name}` is not loaded"))?,
                None => Theme::standard(),
            };
            layouts.push(ThemedLayout {
                layout: layout.clone(),
                theme,
            });
        }
        presets.extend(pack.presets.iter().cloned());
    }
    Ok(Library::new(games, layouts, presets))
}

fn apply_input(session: &mut Session, event: InputEvent) -> Result<(), JsError> {
    match event {
        InputEvent::Item { item, action } => {
            let id: ItemId = ItemId::parse(&item).map_err(js_error)?;
            session.act(id, domain_action(action)).map_err(js_error)
        }
        InputEvent::Note { note, text } => {
            let note: Identifier = Identifier::parse(&note).map_err(js_error)?;
            session.write_note(note, text).map_err(js_error)
        }
        InputEvent::ClosePopup => {
            session.close_popup();
            Ok(())
        }
        InputEvent::Reset => session.reset().map_err(js_error),
        InputEvent::Undo => {
            session.undo();
            Ok(())
        }
        InputEvent::Redo => {
            session.redo();
            Ok(())
        }
        InputEvent::StartArranging => {
            session.start_arranging();
            Ok(())
        }
        InputEvent::StopArranging => {
            session.stop_arranging();
            Ok(())
        }
        InputEvent::ShowLayout { layout } => {
            let id: LayoutId = LayoutId::parse(&layout).map_err(js_error)?;
            if session.composition().contains(&id) {
                session.show_layout(&id);
            } else {
                session.add_layout(id);
            }
            Ok(())
        }
        InputEvent::HideLayout { layout } => {
            session.hide_layout(&LayoutId::parse(&layout).map_err(js_error)?);
            Ok(())
        }
        InputEvent::RemoveLayout { layout } => {
            session.remove_layout(&LayoutId::parse(&layout).map_err(js_error)?);
            Ok(())
        }
        InputEvent::MoveLayout {
            layout,
            target,
            edge,
        } => {
            let layout: LayoutId = LayoutId::parse(&layout).map_err(js_error)?;
            let target: LayoutId = LayoutId::parse(&target).map_err(js_error)?;
            session.move_layout(&layout, &target, domain_edge(edge));
            Ok(())
        }
        InputEvent::SetZoom { percent } => {
            let zoom: Zoom = Zoom::from_percent(percent)
                .ok_or_else(|| JsError::new(&format!("no zoom of {percent}%")))?;
            session.set_zoom(zoom);
            Ok(())
        }
        InputEvent::SetHint {
            list,
            index,
            game,
            kind,
            values,
            note,
            done,
        } => {
            let slot: HintSlot = HintSlot {
                list: Identifier::parse(&list).map_err(js_error)?,
                index,
            };
            let parts: HintParts = HintParts {
                game,
                kind,
                values,
                note,
                done,
            };
            let hint: Hint = hints::hint_from_parts(session.tracker(), parts)
                .ok_or_else(|| JsError::new("this hint does not fit its game"))?;
            session.write_hint(slot, hint).map_err(js_error)
        }
        InputEvent::ToggleHintDone { list, index } => {
            let slot: HintSlot = HintSlot {
                list: Identifier::parse(&list).map_err(js_error)?,
                index,
            };
            session.toggle_hint_done(slot).map_err(js_error)
        }
        InputEvent::UsePreset { preset } => {
            let id: LayoutId = LayoutId::parse(&preset).map_err(js_error)?;
            let composition: Composition = session
                .library()
                .preset(&id)
                .map(|found| found.composition.clone())
                .ok_or_else(|| JsError::new("unknown preset"))?;
            session.use_composition(composition);
            Ok(())
        }
    }
}

fn domain_action(action: ActionName) -> Action {
    match action {
        ActionName::Advance => Action::Advance,
        ActionName::Retreat => Action::Retreat,
        ActionName::CycleMark => Action::CycleMark,
        ActionName::CycleMarkBack => Action::CycleMarkBack,
        ActionName::TogglePopup => Action::TogglePopup,
        ActionName::Nothing => Action::Nothing,
    }
}

fn domain_edge(edge: EdgeName) -> Edge {
    match edge {
        EdgeName::Left => Edge::Left,
        EdgeName::Right => Edge::Right,
        EdgeName::Top => Edge::Top,
        EdgeName::Bottom => Edge::Bottom,
    }
}

fn pack_files(input: PackFilesInput) -> PackFiles {
    let mut files: PackFiles = PackFiles::new();
    for path in input.paths {
        files.add_path(path);
    }
    for file in input.texts {
        files.add_text(file.path, file.content);
    }
    files
}

fn error_view(message: String) -> DiagnosticView {
    DiagnosticView {
        severity: DiagnosticSeverity::Error,
        full_text: format!("error: {message}\n  --> pack.yaml"),
        message,
        location: "pack.yaml".to_string(),
    }
}

fn diagnostic_view(diagnostic: &Diagnostic, files: &PackFiles) -> DiagnosticView {
    let severity: DiagnosticSeverity = match diagnostic.severity {
        Severity::Error => DiagnosticSeverity::Error,
        Severity::Warning => DiagnosticSeverity::Warning,
    };
    let location: String = match &diagnostic.location {
        Location::At(position) => position.to_string(),
        Location::File(file) => file.clone(),
    };
    DiagnosticView {
        severity,
        message: diagnostic.message.clone(),
        location,
        full_text: diagnostic.with_source(files),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_version_is_the_workspace_version() {
        let version: String = engine_version();

        assert_eq!(version, env!("CARGO_PKG_VERSION"));
    }

    fn result(ok: bool, severities: &[DiagnosticSeverity]) -> LoadResult {
        LoadResult {
            ok,
            pack_name: None,
            diagnostics: severities
                .iter()
                .map(|severity| DiagnosticView {
                    severity: *severity,
                    message: "problem".to_string(),
                    location: "pack.yaml".to_string(),
                    full_text: "problem".to_string(),
                })
                .collect(),
        }
    }

    #[test]
    fn a_pack_that_fails_keeps_its_last_valid_version() {
        let mut engine: Engine = Engine::new();
        engine.remember_status("oot", None, &result(true, &[DiagnosticSeverity::Warning]));
        engine.remember_status("oot", None, &result(false, &[DiagnosticSeverity::Error]));
        engine.remember_status("broken", None, &result(false, &[DiagnosticSeverity::Error]));
        let oot: &PackStatusView = &engine.statuses[0];
        assert!(oot.in_use);
        assert_eq!((oot.errors, oot.warnings), (1, 0));
        assert!(!engine.statuses[1].in_use);
        assert_eq!(engine.statuses.len(), 2);
    }
}
