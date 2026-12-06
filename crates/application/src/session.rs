//! A tracking session: the state of the items and the layouts on screen.

use crate::library::{Library, ThemedLayout};
use crate::zoom::Zoom;
use tracker_domain::composition::{Composition, Edge};
use tracker_domain::hint::{Hint, HintSlot};
use tracker_domain::id::{Identifier, ItemId, LayoutId};
use tracker_domain::item::ItemState;
use tracker_domain::layout::Action;
use tracker_domain::tracker::{Command, CommandError, Tracker, TrackerError};

/// How many changes can be undone.
const HISTORY_LIMIT: usize = 200;

/// The state of the tracker and of the screen at one moment, for undo.
#[derive(Debug, Clone, PartialEq)]
struct Snapshot {
    tracker: Tracker,
    composition: Composition,
}

/// The games being tracked and the layouts that show them.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    library: Library,
    tracker: Tracker,
    composition: Composition,
    undo: Vec<Snapshot>,
    redo: Vec<Snapshot>,
    /// The trigger item of the popup open now. It belongs to this screen
    /// only: it is neither saved nor undone.
    open_popup: Option<ItemId>,
    /// Whether the layouts can be moved (docs/07-interface.md §3.4).
    arranging: bool,
    /// How big the tracker is drawn. Each player's own: saved with the
    /// session, never undone nor shared in a room (docs/04-modele-domaine.md §8).
    zoom: Zoom,
}

impl Session {
    /// Opens the games of `library`, every item at its start state, with the
    /// layouts of `composition` that the library has.
    pub fn open(library: Library, composition: Composition) -> Result<Session, TrackerError> {
        let tracker: Tracker = Tracker::new(library.games().to_vec())?;
        let composition: Composition = only_known_layouts(composition, &library);
        Ok(Session {
            library,
            tracker,
            composition,
            undo: Vec::new(),
            redo: Vec::new(),
            open_popup: None,
            arranging: false,
            zoom: Zoom::Normal,
        })
    }

    /// Opens edited packs, keeping the state of the items that still exist
    /// and the layouts that still exist where they were.
    pub fn reopen(previous: &Session, library: Library) -> Result<Session, TrackerError> {
        let tracker: Tracker =
            Tracker::new(library.games().to_vec())?.keeping_state_of(&previous.tracker);
        let composition: Composition = only_known_layouts(previous.composition.clone(), &library);
        Ok(Session {
            library,
            tracker,
            composition,
            undo: Vec::new(),
            redo: Vec::new(),
            open_popup: None,
            arranging: previous.arranging,
            zoom: previous.zoom,
        })
    }

    pub fn library(&self) -> &Library {
        &self.library
    }

    pub fn tracker(&self) -> &Tracker {
        &self.tracker
    }

    pub fn composition(&self) -> &Composition {
        &self.composition
    }

    pub fn open_popup(&self) -> Option<&ItemId> {
        self.open_popup.as_ref()
    }

    pub fn is_arranging(&self) -> bool {
        self.arranging
    }

    pub fn zoom(&self) -> Zoom {
        self.zoom
    }

    pub fn set_zoom(&mut self, zoom: Zoom) {
        self.zoom = zoom;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// A layout of the library and its theme.
    pub fn themed_layout(&self, id: &LayoutId) -> Option<&ThemedLayout> {
        self.library.layout(id)
    }

    /// Does `action` on `item`. The view tells the renderer which action
    /// each input triggers on each item (docs/04-modele-domaine.md §3.4).
    pub fn act(&mut self, item: ItemId, action: Action) -> Result<(), CommandError> {
        let Some(definition) = self.tracker.definition(&item) else {
            return Err(CommandError::UnknownItem(item));
        };
        let has_mark: bool = !definition.marks().is_empty();
        let command: Option<Command> = match action.on_item(definition) {
            Action::Advance => Some(Command::Advance(item)),
            Action::Retreat => Some(Command::Retreat(item)),
            Action::CycleMark => has_mark.then_some(Command::CycleMark { item, mark: 0 }),
            Action::CycleMarkBack => has_mark.then_some(Command::CycleMarkBack { item, mark: 0 }),
            // `on_item` already turned the wheel into another action.
            Action::ScrollForward | Action::ScrollBack => None,
            Action::TogglePopup => {
                self.open_popup = if self.open_popup.as_ref() == Some(&item) {
                    None
                } else {
                    Some(item)
                };
                None
            }
            Action::Nothing => None,
        };
        match command {
            Some(command) => self.apply(command),
            None => Ok(()),
        }
    }

    pub fn close_popup(&mut self) {
        self.open_popup = None;
    }

    /// Writes the text of a note. Typing is not undone letter by letter.
    pub fn write_note(&mut self, note: Identifier, text: String) -> Result<(), CommandError> {
        self.tracker.apply(Command::SetNote { note, text })
    }

    /// Writes a hint in a line of a hint list; a blank hint empties it.
    pub fn write_hint(&mut self, slot: HintSlot, hint: Hint) -> Result<(), CommandError> {
        self.apply(Command::SetHint { slot, hint })
    }

    /// Marks a hint as dealt with, or not any more.
    pub fn toggle_hint_done(&mut self, slot: HintSlot) -> Result<(), CommandError> {
        self.apply(Command::ToggleHintDone(slot))
    }

    /// Every item back to its start state.
    pub fn reset(&mut self) -> Result<(), CommandError> {
        self.open_popup = None;
        self.apply(Command::Reset)
    }

    /// Puts back saved states and notes; unknown items and states that no
    /// longer fit are skipped, so that an old save still opens.
    pub fn restore(
        &mut self,
        items: Vec<(ItemId, ItemState)>,
        notes: Vec<(Identifier, String)>,
        hints: Vec<(HintSlot, Hint)>,
    ) {
        for (item, state) in items {
            // A refused state is a state the edited pack no longer accepts.
            let _skipped = self.tracker.apply(Command::SetItem(item, state));
        }
        for (note, text) in notes {
            let _skipped = self.tracker.apply(Command::SetNote { note, text });
        }
        for (slot, hint) in hints {
            let _skipped = self.tracker.apply(Command::SetHint { slot, hint });
        }
        self.undo.clear();
        self.redo.clear();
    }

    /// A change made by someone else in the room. It goes into the current
    /// state and into every state of the history, so that undo only takes
    /// back the changes made here (docs/06-architecture.md §6.1).
    pub fn apply_remote(&mut self, command: Command) {
        for snapshot in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            // A state of the history may refuse it; it then stays as it was.
            let _skipped = snapshot.tracker.apply(command.clone());
        }
        let _skipped = self.tracker.apply(command);
    }

    /// The composition someone else arranged in the room. Every state of the
    /// history takes it too: undo never moves the layouts of others back.
    pub fn use_remote_composition(&mut self, composition: Composition) {
        let known: Composition = only_known_layouts(composition, &self.library);
        for snapshot in self.undo.iter_mut().chain(self.redo.iter_mut()) {
            snapshot.composition = known.clone();
        }
        self.composition = known;
    }

    /// Replaces everything with the state of a room, which cannot be undone.
    pub fn replace_with(
        &mut self,
        composition: Option<Composition>,
        items: Vec<(ItemId, ItemState)>,
        notes: Vec<(Identifier, String)>,
        hints: Vec<(HintSlot, Hint)>,
    ) {
        // Reset never fails: it refuses nothing.
        let _never = self.tracker.apply(Command::Reset);
        if let Some(composition) = composition {
            self.composition = only_known_layouts(composition, &self.library);
        }
        self.open_popup = None;
        self.restore(items, notes, hints);
    }

    pub fn start_arranging(&mut self) {
        self.arranging = true;
    }

    pub fn stop_arranging(&mut self) {
        self.arranging = false;
    }

    /// Adds a layout of the library to the screen, or shows it again.
    pub fn add_layout(&mut self, layout: LayoutId) {
        if self.library.layout(&layout).is_none() {
            return;
        }
        self.remember();
        self.composition.add(layout);
    }

    pub fn remove_layout(&mut self, layout: &LayoutId) {
        self.remember();
        self.composition.remove(layout);
    }

    pub fn hide_layout(&mut self, layout: &LayoutId) {
        self.remember();
        self.composition.hide(layout);
    }

    pub fn show_layout(&mut self, layout: &LayoutId) {
        self.remember();
        self.composition.show(layout);
    }

    pub fn move_layout(&mut self, layout: &LayoutId, target: &LayoutId, edge: Edge) {
        self.remember();
        self.composition.move_next_to(layout, target, edge);
    }

    /// Replaces the composition, such as with a preset.
    pub fn use_composition(&mut self, composition: Composition) {
        self.remember();
        self.composition = only_known_layouts(composition, &self.library);
    }

    /// Goes back one change; false if there is none.
    pub fn undo(&mut self) -> bool {
        let Some(previous) = self.undo.pop() else {
            return false;
        };
        self.redo.push(self.snapshot());
        self.restore_snapshot(previous);
        true
    }

    /// Does again the last undone change; false if there is none.
    pub fn redo(&mut self) -> bool {
        let Some(next) = self.redo.pop() else {
            return false;
        };
        self.undo.push(self.snapshot());
        self.restore_snapshot(next);
        true
    }

    fn apply(&mut self, command: Command) -> Result<(), CommandError> {
        let before: Snapshot = self.snapshot();
        self.tracker.apply(command)?;
        if self.tracker != before.tracker {
            self.push_undo(before);
        }
        Ok(())
    }

    /// Keeps the current state, before a change of the composition.
    fn remember(&mut self) {
        let before: Snapshot = self.snapshot();
        self.push_undo(before);
    }

    fn push_undo(&mut self, snapshot: Snapshot) {
        self.undo.push(snapshot);
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            tracker: self.tracker.clone(),
            composition: self.composition.clone(),
        }
    }

    fn restore_snapshot(&mut self, snapshot: Snapshot) {
        self.tracker = snapshot.tracker;
        self.composition = snapshot.composition;
        self.open_popup = None;
    }
}

/// `composition` without the layouts the library does not have.
fn only_known_layouts(mut composition: Composition, library: &Library) -> Composition {
    let unknown: Vec<LayoutId> = composition
        .layouts()
        .into_iter()
        .filter(|layout| library.layout(layout).is_none())
        .cloned()
        .collect();
    for layout in &unknown {
        composition.remove(layout);
    }
    composition
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracker_domain::asset::{AssetPath, Image};
    use tracker_domain::game::Game;
    use tracker_domain::hint::HintCatalog;
    use tracker_domain::id::{GameId, PackId};
    use tracker_domain::item::{ItemDefinition, Progression};
    use tracker_domain::layout::{ItemActions, ItemNode, Layout, LayoutBody, LayoutNode};
    use tracker_domain::theme::Theme;

    fn identifier(text: &str) -> Identifier {
        Identifier::parse(text).unwrap()
    }

    fn bow() -> ItemId {
        ItemId::new(GameId::new(identifier("oot")), identifier("bow"))
    }

    fn layout_id(name: &str) -> LayoutId {
        LayoutId::new(PackId::new(identifier("oot-test")), identifier(name))
    }

    fn layout(name: &str) -> ThemedLayout {
        ThemedLayout {
            layout: Layout {
                id: layout_id(name),
                name: name.to_string(),
                theme: None,
                body: LayoutBody::Flow {
                    background: None,
                    content: vec![LayoutNode::Item(ItemNode {
                        item: bow(),
                        style: None,
                        actions: ItemActions::standard(),
                    })],
                },
            },
            theme: Theme::standard(),
        }
    }

    fn library() -> Library {
        let pack = PackId::new(identifier("oot-test"));
        let game = Game {
            id: GameId::new(identifier("oot")),
            name: "Ocarina of Time".to_string(),
            hints: HintCatalog::empty(),
            items: vec![ItemDefinition::new(
                bow(),
                "Bow".to_string(),
                Image::whole(AssetPath::new(pack, "bow.png".to_string())),
                Progression::Toggle,
            )],
        };
        Library::new(
            vec![game],
            vec![layout("compact"), layout("notes")],
            Vec::new(),
        )
    }

    fn session() -> Session {
        let mut composition = Composition::empty();
        composition.add(layout_id("compact"));
        Session::open(library(), composition).unwrap()
    }

    #[test]
    fn a_session_opens_at_zoom_x1() {
        assert_eq!(session().zoom(), Zoom::Normal);
    }

    #[test]
    fn the_zoom_is_kept_when_packs_reload_and_is_not_undone() {
        let mut session = session();
        session.act(bow(), Action::Advance).unwrap();

        session.set_zoom(Zoom::Double);
        session.undo();
        let reopened = Session::reopen(&session, library()).unwrap();

        assert_eq!(reopened.zoom(), Zoom::Double);
    }

    #[test]
    fn advancing_obtains_the_item() {
        let mut session = session();

        session.act(bow(), Action::Advance).unwrap();

        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
    }

    #[test]
    fn a_change_can_be_undone_and_redone() {
        let mut session = session();
        session.act(bow(), Action::Advance).unwrap();

        let undone = session.undo();
        let state_after_undo = session.tracker().state(&bow());
        let redone = session.redo();

        assert!(undone && redone);
        assert_eq!(state_after_undo, Some(ItemState::at(0)));
        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
    }

    #[test]
    fn undo_keeps_the_changes_of_others() {
        let mut session = session();
        session.add_layout(layout_id("notes"));

        session.apply_remote(Command::SetItem(bow(), ItemState::at(1)));
        session.undo();

        assert_eq!(session.composition().layouts(), vec![&layout_id("compact")]);
        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
    }

    #[test]
    fn a_remote_composition_cannot_be_undone() {
        let mut session = session();
        session.add_layout(layout_id("notes"));
        let mut remote = Composition::empty();
        remote.add(layout_id("compact"));

        session.use_remote_composition(remote);
        session.undo();

        assert_eq!(session.composition().layouts(), vec![&layout_id("compact")]);
    }

    #[test]
    fn the_state_of_a_room_replaces_the_session() {
        let mut session = session();
        session
            .write_note(identifier("first"), "mine".to_string())
            .unwrap();

        session.replace_with(
            None,
            vec![(bow(), ItemState::at(1))],
            Vec::new(),
            Vec::new(),
        );

        assert_eq!(session.tracker().note(&identifier("first")), "");
        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
        assert!(!session.can_undo());
    }

    #[test]
    fn a_new_change_forgets_what_was_undone() {
        let mut session = session();
        session.act(bow(), Action::Advance).unwrap();
        session.undo();

        session.act(bow(), Action::Retreat).unwrap();

        assert!(!session.can_redo());
    }

    #[test]
    fn showing_another_layout_can_be_undone() {
        let mut session = session();

        session.add_layout(layout_id("notes"));
        session.undo();

        assert_eq!(session.composition().layouts(), vec![&layout_id("compact")]);
    }

    #[test]
    fn layouts_the_library_does_not_have_are_left_out() {
        let mut composition = Composition::empty();
        composition.add(layout_id("compact"));
        composition.add(layout_id("gone"));

        let session = Session::open(library(), composition).unwrap();

        assert_eq!(session.composition().layouts(), vec![&layout_id("compact")]);
    }

    #[test]
    fn a_popup_opens_and_closes_on_its_trigger() {
        let mut session = session();

        session.act(bow(), Action::TogglePopup).unwrap();
        let opened = session.open_popup().cloned();
        session.act(bow(), Action::TogglePopup).unwrap();

        assert_eq!(opened, Some(bow()));
        assert_eq!(session.open_popup(), None);
        assert!(!session.can_undo());
    }

    #[test]
    fn a_save_is_restored_without_its_unknown_items() {
        let mut session = session();
        let ghost = ItemId::new(GameId::new(identifier("oot")), identifier("ghost"));

        session.restore(
            vec![(bow(), ItemState::at(1)), (ghost, ItemState::at(1))],
            vec![(identifier("notes"), "WotH: Deku".to_string())],
            Vec::new(),
        );

        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
        assert_eq!(session.tracker().note(&identifier("notes")), "WotH: Deku");
        assert!(!session.can_undo());
    }
}
