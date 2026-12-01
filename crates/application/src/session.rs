//! A tracking session: the open games, their state and the layout shown.

use crate::input::{Button, ItemInput, WheelDirection};
use tracker_domain::game::Game;
use tracker_domain::id::ItemId;
use tracker_domain::layout::Layout;
use tracker_domain::theme::Theme;
use tracker_domain::tracker::{Command, CommandError, Tracker, TrackerError};

/// The games being tracked and the layout that shows them.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    tracker: Tracker,
    layout: Layout,
    theme: Theme,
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

    /// Applies what the player did on `item`, with the default actions of
    /// docs/04-modele-domaine.md §3.4.
    pub fn item_input(&mut self, item: ItemId, input: ItemInput) -> Result<(), CommandError> {
        let command: Option<Command> = match input {
            ItemInput::Press(Button::Left) | ItemInput::Wheel(WheelDirection::Up) => {
                Some(Command::Advance(item))
            }
            ItemInput::Press(Button::Right) | ItemInput::Wheel(WheelDirection::Down) => {
                Some(Command::Retreat(item))
            }
            // The middle button cycles the first mark, if the item has one.
            ItemInput::Press(Button::Middle) => {
                let has_mark: bool = self
                    .tracker
                    .definition(&item)
                    .is_some_and(|definition| !definition.marks().is_empty());
                has_mark.then_some(Command::CycleMark { item, mark: 0 })
            }
        };
        match command {
            Some(command) => self.tracker.apply(command),
            None => Ok(()),
        }
    }

    /// Every item back to its start state.
    pub fn reset(&mut self) -> Result<(), CommandError> {
        self.tracker.apply(Command::Reset)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracker_domain::asset::{AssetPath, Image};
    use tracker_domain::id::{GameId, Identifier, LayoutId, PackId};
    use tracker_domain::item::{ItemDefinition, ItemState, Progression};
    use tracker_domain::layout::{ItemNode, LayoutNode};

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
            content: vec![LayoutNode::Item(ItemNode {
                item: bow(),
                style: None,
            })],
        };
        Session::open(vec![game], layout, Theme::standard()).unwrap()
    }

    #[test]
    fn a_left_click_obtains_the_item() {
        let mut session = session();

        session
            .item_input(bow(), ItemInput::Press(Button::Left))
            .unwrap();

        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
    }

    #[test]
    fn a_right_click_goes_backwards() {
        let mut session = session();

        session
            .item_input(bow(), ItemInput::Press(Button::Right))
            .unwrap();

        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
    }

    #[test]
    fn the_wheel_moves_both_ways() {
        let mut session = session();

        session
            .item_input(bow(), ItemInput::Wheel(WheelDirection::Up))
            .unwrap();
        session
            .item_input(bow(), ItemInput::Wheel(WheelDirection::Down))
            .unwrap();

        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(0)));
    }

    #[test]
    fn reset_clears_every_item() {
        let mut session = session();
        session
            .item_input(bow(), ItemInput::Press(Button::Left))
            .unwrap();

        session.reset().unwrap();

        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(0)));
    }
}
