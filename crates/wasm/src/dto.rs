//! Data exchanged with the TypeScript side. Plain structures only: the rules
//! live in the other crates.

use serde::{Deserialize, Serialize};
use tracker_view::tree::{ActionName, AssetRef, ViewTree};
use tsify::Tsify;

/// The files of a pack, as the host read them.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct PackFilesInput {
    /// Every file of the pack, relative to its folder.
    pub paths: Vec<String>,
    /// The content of its YAML files.
    pub texts: Vec<TextFile>,
}

/// One text file of a pack.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct TextFile {
    pub path: String,
    pub content: String,
}

/// What loading a pack gave.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct LoadResult {
    /// True when the pack loaded without error.
    pub ok: bool,
    pub pack_name: Option<String>,
    pub diagnostics: Vec<DiagnosticView>,
}

/// A downloaded pack, read but not kept: its errors, if any.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub ok: bool,
    pub diagnostics: Vec<DiagnosticView>,
}

/// One error or warning, ready to display.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticView {
    pub severity: DiagnosticSeverity,
    pub message: String,
    /// `file:line:column`, or a file.
    pub location: String,
    /// The message, the location and the line it points to, ready to print.
    pub full_text: String,
}

/// Whether the pack can load despite the problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum DiagnosticSeverity {
    Error,
    Warning,
}

/// The current view, absent while no pack is open.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ViewResult {
    pub tree: Option<ViewTree>,
}

/// A side of a zone, where a layout is dropped.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum EdgeName {
    Left,
    Right,
    Top,
    Bottom,
}

/// A raw input from the renderer (docs/06-architecture.md §4.3).
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum InputEvent {
    /// An input on an item, with the action the view gave for that input.
    Item {
        item: String,
        action: ActionName,
    },
    /// The new text of a note.
    Note {
        note: String,
        text: String,
    },
    ClosePopup,
    Reset,
    Undo,
    Redo,
    StartArranging,
    StopArranging,
    /// Puts a layout on screen, or shows it again.
    ShowLayout {
        layout: String,
    },
    HideLayout {
        layout: String,
    },
    RemoveLayout {
        layout: String,
    },
    MoveLayout {
        layout: String,
        target: String,
        edge: EdgeName,
    },
    /// Draws the tracker bigger: 100, 150 or 200 percent.
    SetZoom {
        percent: u32,
    },
    UsePreset {
        preset: String,
    },
    /// Writes line `index` of the hint list `list`; values follow the fields
    /// of the kind, as ids or texts. A blank hint empties the line.
    SetHint {
        list: String,
        index: u32,
        game: String,
        kind: String,
        values: Vec<Option<String>>,
        note: String,
        done: bool,
    },
    ToggleHintDone {
        list: String,
        index: u32,
    },
}

/// What a field of a hint holds.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum HintFieldName {
    Zone,
    Goal,
    Location,
    Item,
    Text,
}

/// An entry the hint editor offers, such as a zone.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct NamedView {
    pub id: String,
    pub name: String,
}

/// A hint kind and the fields it asks for.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct HintKindChoices {
    pub id: String,
    pub name: String,
    pub fields: Vec<HintFieldName>,
}

/// Everything the hint editor of a game offers (docs/07-interface.md §3.5).
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct HintCatalogView {
    pub kinds: Vec<HintKindChoices>,
    pub zones: Vec<NamedView>,
    pub goals: Vec<NamedView>,
    pub locations: Vec<NamedView>,
    pub items: Vec<NamedView>,
}

/// The hint catalog of a game, if the game is open.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct HintCatalogResult {
    pub catalog: Option<HintCatalogView>,
}

/// A key pressed with its modifiers; `command` is Ctrl, or Cmd on macOS.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct KeyInput {
    pub key: String,
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
}

/// What a shortcut asks the host to do.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutName {
    Undo,
    Redo,
    ToggleArranging,
    Reset,
    Escape,
    Home,
    JoinRoom,
    PopOut,
}

/// The shortcut of a key, if any.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutResult {
    pub shortcut: Option<ShortcutName>,
}

/// A saved session: what is on screen and the state of every item.
/// `version` lets a later tracker read older saves (docs/06-architecture.md §7).
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct SessionSave {
    pub version: u32,
    pub arrangement: Option<ArrangementSave>,
    pub hidden: Vec<String>,
    pub items: Vec<ItemSave>,
    pub notes: Vec<NoteSave>,
    #[serde(default)]
    pub hints: Vec<HintSave>,
    /// The zoom in percent (docs/07-interface.md §3.3); x1 when absent.
    #[serde(default)]
    pub zoom: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct HintSave {
    pub list: String,
    pub index: u32,
    pub game: String,
    pub kind: String,
    pub values: Vec<Option<String>>,
    pub note: String,
    pub done: bool,
}

/// The zones of the window, as saved.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ArrangementSave {
    Pane { layout: String },
    Split { row: bool, parts: Vec<PartSave> },
}

/// A zone of a split. Saves of version 1 also have a `share`, which is no
/// longer read: layouts keep their size (docs/05-format-packs.md §6.5).
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct PartSave {
    pub arrangement: ArrangementSave,
}

#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ItemSave {
    pub item: String,
    pub progress: u32,
    pub marks: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct NoteSave {
    pub note: String,
    pub text: String,
}

/// Where the room stands (docs/07-interface.md §3.6).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum RoomStatusName {
    Connecting,
    Connected,
    Reconnecting,
    Refused,
    Closed,
}

/// Why the server refused to join.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum RefusalName {
    VersionMismatch,
    WrongPassword,
    TooManyAttempts,
    InvalidRoom,
    ServerFull,
    BadMessage,
    TooFast,
    RoomExists,
    NoSuchRoom,
}

/// What the player asked: create a room, join an open one, or come back to
/// the room of a saved session (docs/07-interface.md §3.6).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum JoinModeName {
    Create,
    Join,
    Rejoin,
}

/// The room joined, as the toolbar shows it.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct RoomView {
    pub name: String,
    pub status: RoomStatusName,
    pub refusal: Option<RefusalName>,
    pub participants: Vec<String>,
}

/// The room, if one is joined.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct RoomResult {
    pub room: Option<RoomView>,
}

/// One open room of the server, for the home screen (docs/07-interface.md
/// §3.1). A room with a password gives neither participants nor title.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct OpenRoomView {
    pub name: String,
    pub protected: bool,
    pub participants: Option<u32>,
    pub title: Option<String>,
}

/// The open rooms, once the server answered; `None` for any other message.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct OpenRoomsResult {
    pub rooms: Option<Vec<OpenRoomView>>,
}

/// A preset the home screen offers.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct PresetView {
    /// `pack/name`, to give back to `startPreset`.
    pub id: String,
    pub name: String,
    pub pack_name: String,
    /// The artwork of its pack, if it has one.
    pub illustration: Option<AssetRef>,
    /// The ids of the layouts it shows.
    pub layouts: Vec<String>,
}

/// Every preset of the loaded packs, in the order the packs were loaded.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct PresetsResult {
    pub presets: Vec<PresetView>,
}

/// One line of the recent sessions (docs/07-interface.md §3.1).
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct RecentSessionView {
    /// The key under which the host keeps the saved session.
    pub id: String,
    pub title: String,
    pub room: Option<String>,
    /// Milliseconds since 1970.
    pub saved_at: u64,
    /// Where the desktop window was.
    #[serde(default)]
    pub window: Option<WindowPlaceView>,
}

/// The place and size of the desktop window, in pixels of the screen.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct WindowPlaceView {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// The recent sessions, newest first.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct RecentSessions {
    pub sessions: Vec<RecentSessionView>,
}

/// The recent sessions after a save, and the saves the host can delete.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct RememberResult {
    pub sessions: Vec<RecentSessionView>,
    pub forgotten: Vec<String>,
}

/// The layouts of one pack, on the composition screen.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct PackLayoutsView {
    pub pack_name: String,
    pub layouts: Vec<LayoutChoiceView>,
}

/// A layout the player can tick.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct LayoutChoiceView {
    /// `pack/name`.
    pub id: String,
    pub name: String,
}

/// Every layout of the loaded packs, by pack.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct LayoutChoicesResult {
    pub packs: Vec<PackLayoutsView>,
}

/// The player's settings as they are saved (docs/07-interface.md §3.8).
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct SettingsSave {
    pub version: u32,
    pub player_name: String,
    /// A self-hosted room server; absent for the official one.
    pub server: Option<String>,
    /// An unofficial pack store; absent for the official one.
    #[serde(default)]
    pub store: Option<String>,
    /// Every key of every shortcut.
    pub shortcuts: Vec<ShortcutKeySave>,
    #[serde(default)]
    pub always_on_top: bool,
    /// Where the desktop window was last on the home screen.
    #[serde(default)]
    pub window: Option<WindowPlaceView>,
    /// Where the player last put a tracker; only its position is used.
    #[serde(default)]
    pub tracker_window: Option<WindowPlaceView>,
    /// Whether the desktop app looks for updates when it starts; on by default.
    #[serde(default = "checks_updates")]
    pub check_updates: bool,
    /// Whether the toolbar shows on hover, as well as with Escape; on by default.
    #[serde(default = "shows_toolbar_on_hover")]
    pub toolbar_on_hover: bool,
}

/// Settings saved before this setting existed show the toolbar on hover.
fn shows_toolbar_on_hover() -> bool {
    true
}

/// Settings saved before this setting existed look for updates.
fn checks_updates() -> bool {
    true
}

/// One key of a shortcut.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutKeySave {
    pub shortcut: ShortcutName,
    pub key: KeyInput,
}

/// A shortcut and its keys, on the settings screen.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutEntryView {
    pub shortcut: ShortcutName,
    pub label: String,
    pub keys: Vec<KeyInput>,
}

/// Every shortcut, in the order of the settings screen.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutListResult {
    pub shortcuts: Vec<ShortcutEntryView>,
}

/// A new key for a shortcut.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct BindInput {
    pub shortcut: ShortcutName,
    pub key: KeyInput,
}

/// A pack folder and how its last reading went (docs/07-interface.md §3.9).
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct PackStatusView {
    /// The folder the host read it from.
    pub folder: String,
    /// Absent when even `pack.yaml` could not be read.
    pub name: Option<String>,
    pub version: Option<String>,
    pub authors: Vec<String>,
    pub description: Option<String>,
    /// Whether a version of the pack is in use: the last one without errors.
    pub in_use: bool,
    pub errors: u32,
    pub warnings: u32,
    pub diagnostics: Vec<DiagnosticView>,
}

/// Every pack folder read, in the order they were first read.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct PackStatusResult {
    pub packs: Vec<PackStatusView>,
}
