//! A tracking session: the open games, their state and the layout shown.

use tracker_domain::game::Game;
use tracker_domain::id::{Identifier, ItemId};
use tracker_domain::layout::{Action, Layout};
use tracker_domain::theme::Theme;
use tracker_domain::tracker::{Command, CommandError, Tracker, TrackerError};

/// The games being tracked and the layout that shows them.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    tracker: Tracker,
    layout: Layout,
    theme: Theme,
    /// The trigger item of the popup open now. It belongs to this screen
    /// only: it is not part of the tracker state.
    open_popup: Option<ItemId>,
}

impl Session {
    /// Opens `games`, shown by `layout` with `theme`, every item at its
    /// start state.
    pub fn open(games: Vec<Game>, layout: Layout, theme: Theme) -> Result<Session, TrackerError> {
        let tracker: Tracker = Tracker::new(games)?;
        Ok(Session {
            tracker,
            layout,
            theme,
            open_popup: None,
        })
    }

    /// Opens an edited version of the pack shown by `previous`, keeping the
    /// state of the items that still exist.
    pub fn reopen(
        previous: &Session,
        games: Vec<Game>,
        layout: Layout,
        theme: Theme,
    ) -> Result<Session, TrackerError> {
        let tracker: Tracker = Tracker::new(games)?.keeping_state_of(&previous.tracker);
        Ok(Session {
            tracker,
            layout,
            theme,
            open_popup: None,
        })
    }

    pub fn tracker(&self) -> &Tracker {
        &self.tracker
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn open_popup(&self) -> Option<&ItemId> {
        self.open_popup.as_ref()
    }

    /// Does `action` on `item`. The view tells the renderer which action
    /// each input triggers on each item (docs/04-modele-domaine.md §3.4).
    pub fn act(&mut self, item: ItemId, action: Action) -> Result<(), CommandError> {
        let command: Option<Command> = match action {
            Action::Advance => Some(Command::Advance(item)),
            Action::Retreat => Some(Command::Retreat(item)),
            Action::CycleMark => {
                let has_mark: bool = self
                    .tracker
                    .definition(&item)
                    .is_some_and(|definition| !definition.marks().is_empty());
                has_mark.then_some(Command::CycleMark { item, mark: 0 })
            }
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
            Some(command) => self.tracker.apply(command),
            None => Ok(()),
        }
    }

    pub fn close_popup(&mut self) {
        self.open_popup = None;
    }

    /// Writes the text of a note.
    pub fn write_note(&mut self, note: Identifier, text: String) -> Result<(), CommandError> {
        self.tracker.apply(Command::SetNote { note, text })
    }

    /// Every item back to its start state.
    pub fn reset(&mut self) -> Result<(), CommandError> {
        self.open_popup = None;
        self.tracker.apply(Command::Reset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracker_domain::asset::{AssetPath, Image};
    use tracker_domain::id::{GameId, LayoutId, PackId};
    use tracker_domain::item::{ItemDefinition, ItemState, Progression};
    use tracker_domain::layout::{ItemActions, ItemNode, LayoutNode, Resize};

    fn identifier(text: &str) -> Identifier {
        Identifier::parse(text).unwrap()
    }

    fn bow() -> ItemId {
        ItemId::new(GameId::new(identifier("oot")), identifier("bow"))
    }

    fn session() -> Session {
        let pack = PackId::new(identifier("oot-test"));
        let game = Game {
            id: GameId::new(identifier("oot")),
            name: "Ocarina of Time".to_string(),
            items: vec![ItemDefinition::new(
                bow(),
                "Bow".to_string(),
                Image::whole(AssetPath::new(pack.clone(), "bow.png".to_string())),
                Progression::Toggle,
            )],
        };
        let layout = Layout {
            id: LayoutId::new(pack, identifier("compact")),
            name: "Compact".to_string(),
            theme: None,
            resize: Resize::Scale,
            content: vec![LayoutNode::Item(ItemNode {
                item: bow(),
                style: None,
                actions: ItemActions::standard(),
            })],
        };
        Session::open(vec![game], layout, Theme::standard()).unwrap()
    }

    #[test]
    fn advancing_obtains_the_item() {
        let mut session = session();

        session.act(bow(), Action::Advance).unwrap();

        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
    }

    #[test]
    fn retreating_goes_backwards() {
        let mut session = session();

        session.act(bow(), Action::Retreat).unwrap();

        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
    }

    #[test]
    fn cycling_the_mark_of_an_item_without_marks_does_nothing() {
        let mut session = session();

        session.act(bow(), Action::CycleMark).unwrap();

        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(0)));
    }

    #[test]
    fn a_popup_opens_and_closes_on_its_trigger() {
        let mut session = session();

        session.act(bow(), Action::TogglePopup).unwrap();
        let opened = session.open_popup().cloned();
        session.act(bow(), Action::TogglePopup).unwrap();

        assert_eq!(opened, Some(bow()));
        assert_eq!(session.open_popup(), None);
        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(0)));
    }

    #[test]
    fn reset_clears_every_item() {
        let mut session = session();
        session.act(bow(), Action::Advance).unwrap();

        session.reset().unwrap();

        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(0)));
    }
}
