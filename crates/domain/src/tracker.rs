//! The tracker: the items of the open games and their state, changed only
//! through commands (docs/04-modele-domaine.md §4).

use crate::game::Game;
use crate::hint::{Hint, HintCatalog, HintError, HintSlot};
use crate::id::{GameId, Identifier, ItemId};
use crate::item::{ItemDefinition, ItemState};
use std::collections::BTreeMap;
use std::fmt;

/// A change asked by the player, a room or a save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// One step further, cyclic.
    Advance(ItemId),
    /// One step back, cyclic.
    Retreat(ItemId),
    /// The next value of one mark of the item, cyclic.
    CycleMark { item: ItemId, mark: usize },
    /// The previous value of one mark of the item, cyclic.
    CycleMarkBack { item: ItemId, mark: usize },
    /// A full state, from a room or a save.
    SetItem(ItemId, ItemState),
    /// The text of a note of the layout.
    SetNote { note: Identifier, text: String },
    /// Writes a hint in a line of a hint list; a blank hint empties it.
    SetHint { slot: HintSlot, hint: Hint },
    /// Marks a hint as dealt with, or not any more.
    ToggleHintDone(HintSlot),
    /// Every item back to its start state, every note emptied.
    Reset,
}

/// Why a command was refused. The state is left unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandError {
    UnknownItem(ItemId),
    InvalidState { item: ItemId, state: ItemState },
    UnknownGame(GameId),
    InvalidHint(HintError),
}

impl fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CommandError::UnknownItem(item) => write!(formatter, "unknown item {item}"),
            CommandError::InvalidState { item, state } => write!(
                formatter,
                "progress {} does not fit item {item}",
                state.progress
            ),
            CommandError::UnknownGame(game) => write!(formatter, "unknown game {game}"),
            CommandError::InvalidHint(error) => write!(formatter, "{error}"),
        }
    }
}

/// Why games cannot be opened together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackerError {
    DuplicateGame(GameId),
    DuplicateItem(ItemId),
}

impl fmt::Display for TrackerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TrackerError::DuplicateGame(game) => write!(formatter, "the game {game} is open twice"),
            TrackerError::DuplicateItem(item) => {
                write!(formatter, "the item {item} is defined twice")
            }
        }
    }
}

/// The open games and the state of their items.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tracker {
    games: Vec<GameId>,
    definitions: BTreeMap<ItemId, ItemDefinition>,
    /// Only the items that left their start state (docs/04-modele-domaine.md §4.1).
    states: BTreeMap<ItemId, ItemState>,
    /// The notes that are not empty.
    notes: BTreeMap<Identifier, String>,
    /// The hint kinds and lists of each game.
    hint_catalogs: BTreeMap<GameId, HintCatalog>,
    /// The hints written, by line of hint list.
    hints: BTreeMap<HintSlot, Hint>,
}

impl Tracker {
    /// A tracker with every item at its start state.
    pub fn new(games: Vec<Game>) -> Result<Tracker, TrackerError> {
        let mut game_ids: Vec<GameId> = Vec::new();
        let mut definitions: BTreeMap<ItemId, ItemDefinition> = BTreeMap::new();
        let mut hint_catalogs: BTreeMap<GameId, HintCatalog> = BTreeMap::new();
        for game in games {
            if game_ids.contains(&game.id) {
                return Err(TrackerError::DuplicateGame(game.id));
            }
            hint_catalogs.insert(game.id.clone(), game.hints);
            game_ids.push(game.id);
            for definition in game.items {
                let id: ItemId = definition.id().clone();
                if definitions.insert(id.clone(), definition).is_some() {
                    return Err(TrackerError::DuplicateItem(id));
                }
            }
        }
        Ok(Tracker {
            games: game_ids,
            definitions,
            states: BTreeMap::new(),
            notes: BTreeMap::new(),
            hint_catalogs,
            hints: BTreeMap::new(),
        })
    }

    pub fn games(&self) -> &[GameId] {
        &self.games
    }

    /// Takes over the state of `previous`, for a pack that was edited: items
    /// that still exist and accept their old state keep it, notes are kept,
    /// the rest starts over (docs/06-architecture.md §5).
    pub fn keeping_state_of(mut self, previous: &Tracker) -> Tracker {
        for (item, state) in &previous.states {
            let still_fits: bool = self
                .definitions
                .get(item)
                .is_some_and(|definition| definition.accepts(state));
            if still_fits {
                self.store(item.clone(), state.clone());
            }
        }
        self.notes = previous.notes.clone();
        for (slot, hint) in &previous.hints {
            if self.check_hint(hint).is_ok() {
                self.hints.insert(slot.clone(), hint.clone());
            }
        }
        self
    }

    /// The hint kinds and lists of a game.
    pub fn hint_catalog(&self, game: &GameId) -> Option<&HintCatalog> {
        self.hint_catalogs.get(game)
    }

    /// The hint written in a line of a hint list, if any.
    pub fn hint(&self, slot: &HintSlot) -> Option<&Hint> {
        self.hints.get(slot)
    }

    /// Every hint written, for saves.
    pub fn hints(&self) -> impl Iterator<Item = (&HintSlot, &Hint)> {
        self.hints.iter()
    }

    fn check_hint(&self, hint: &Hint) -> Result<(), CommandError> {
        let catalog: &HintCatalog = self
            .hint_catalogs
            .get(&hint.game)
            .ok_or_else(|| CommandError::UnknownGame(hint.game.clone()))?;
        hint.check(catalog, &|item| self.definitions.contains_key(item))
            .map_err(CommandError::InvalidHint)
    }

    /// The items that left their start state, for saves.
    pub fn changed_states(&self) -> impl Iterator<Item = (&ItemId, &ItemState)> {
        self.states.iter()
    }

    /// The notes that are not empty, for saves.
    pub fn notes(&self) -> impl Iterator<Item = (&Identifier, &str)> {
        self.notes.iter().map(|(note, text)| (note, text.as_str()))
    }

    /// The text of a note, empty if nobody wrote in it.
    pub fn note(&self, note: &Identifier) -> &str {
        self.notes.get(note).map_or("", String::as_str)
    }

    pub fn definition(&self, item: &ItemId) -> Option<&ItemDefinition> {
        self.definitions.get(item)
    }

    /// The current state of `item`, or `None` if no open game defines it.
    pub fn state(&self, item: &ItemId) -> Option<ItemState> {
        let definition: &ItemDefinition = self.definitions.get(item)?;
        let state: ItemState = match self.states.get(item) {
            Some(stored) => stored.clone(),
            None => definition.initial_state(),
        };
        Some(state)
    }

    /// Applies `command`, or refuses it and changes nothing.
    pub fn apply(&mut self, command: Command) -> Result<(), CommandError> {
        match command {
            Command::Advance(item) => {
                let (definition, state) = self.definition_and_state(&item)?;
                let next: ItemState = definition.advance(&state);
                self.store(item, next);
                Ok(())
            }
            Command::Retreat(item) => {
                let (definition, state) = self.definition_and_state(&item)?;
                let previous: ItemState = definition.retreat(&state);
                self.store(item, previous);
                Ok(())
            }
            Command::CycleMark { item, mark } => {
                let (definition, state) = self.definition_and_state(&item)?;
                let next: ItemState = definition.cycle_mark(&state, mark);
                self.store(item, next);
                Ok(())
            }
            Command::CycleMarkBack { item, mark } => {
                let (definition, state) = self.definition_and_state(&item)?;
                let previous: ItemState = definition.cycle_mark_back(&state, mark);
                self.store(item, previous);
                Ok(())
            }
            Command::SetItem(item, state) => {
                let definition: &ItemDefinition = self
                    .definitions
                    .get(&item)
                    .ok_or_else(|| CommandError::UnknownItem(item.clone()))?;
                if !definition.accepts(&state) {
                    return Err(CommandError::InvalidState { item, state });
                }
                self.store(item, state);
                Ok(())
            }
            Command::SetNote { note, text } => {
                if text.is_empty() {
                    self.notes.remove(&note);
                } else {
                    self.notes.insert(note, text);
                }
                Ok(())
            }
            Command::SetHint { slot, hint } => {
                self.check_hint(&hint)?;
                if hint.is_blank() {
                    self.hints.remove(&slot);
                } else {
                    self.hints.insert(slot, hint);
                }
                Ok(())
            }
            Command::ToggleHintDone(slot) => {
                if let Some(hint) = self.hints.get_mut(&slot) {
                    hint.done = !hint.done;
                }
                Ok(())
            }
            Command::Reset => {
                self.states.clear();
                self.notes.clear();
                self.hints.clear();
                Ok(())
            }
        }
    }

    fn definition_and_state(
        &self,
        item: &ItemId,
    ) -> Result<(&ItemDefinition, ItemState), CommandError> {
        let definition: &ItemDefinition = self
            .definitions
            .get(item)
            .ok_or_else(|| CommandError::UnknownItem(item.clone()))?;
        let state: ItemState = match self.states.get(item) {
            Some(stored) => stored.clone(),
            None => definition.initial_state(),
        };
        Ok((definition, state))
    }

    /// Keeps only the states that differ from the start state.
    fn store(&mut self, item: ItemId, state: ItemState) {
        let is_initial: bool = self
            .definitions
            .get(&item)
            .is_some_and(|definition| definition.initial_state() == state);
        if is_initial {
            self.states.remove(&item);
        } else {
            self.states.insert(item, state);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset::{AssetPath, Image};
    use crate::id::{Identifier, PackId};
    use crate::item::Progression;

    fn oot() -> GameId {
        GameId::new(Identifier::parse("oot").unwrap())
    }

    fn item_id(name: &str) -> ItemId {
        ItemId::new(oot(), Identifier::parse(name).unwrap())
    }

    fn toggle(name: &str) -> ItemDefinition {
        ItemDefinition::new(
            item_id(name),
            name.to_string(),
            Image::whole(AssetPath::new(
                PackId::new(Identifier::parse("oot-standard").unwrap()),
                format!("{name}.png"),
            )),
            Progression::Toggle,
        )
    }

    fn tracker() -> Tracker {
        Tracker::new(vec![Game {
            id: oot(),
            name: "Ocarina of Time".to_string(),
            items: vec![toggle("bow"), toggle("fire-arrow")],
            hints: HintCatalog::empty(),
        }])
        .unwrap()
    }

    #[test]
    fn items_start_at_their_start_state() {
        let tracker = tracker();

        assert_eq!(tracker.state(&item_id("bow")), Some(ItemState::at(0)));
    }

    #[test]
    fn advancing_an_item_changes_only_that_item() {
        let mut tracker = tracker();

        tracker.apply(Command::Advance(item_id("bow"))).unwrap();

        assert_eq!(tracker.state(&item_id("bow")), Some(ItemState::at(1)));
        assert_eq!(
            tracker.state(&item_id("fire-arrow")),
            Some(ItemState::at(0))
        );
    }

    #[test]
    fn retreating_cycles_backwards() {
        let mut tracker = tracker();

        tracker.apply(Command::Retreat(item_id("bow"))).unwrap();

        assert_eq!(tracker.state(&item_id("bow")), Some(ItemState::at(1)));
    }

    #[test]
    fn setting_a_state_twice_changes_nothing_more() {
        let mut tracker = tracker();
        let command = Command::SetItem(item_id("bow"), ItemState::at(1));

        tracker.apply(command.clone()).unwrap();
        tracker.apply(command).unwrap();

        assert_eq!(tracker.state(&item_id("bow")), Some(ItemState::at(1)));
    }

    #[test]
    fn an_invalid_state_is_refused_and_changes_nothing() {
        let mut tracker = tracker();

        let result = tracker.apply(Command::SetItem(item_id("bow"), ItemState::at(5)));

        assert_eq!(
            result,
            Err(CommandError::InvalidState {
                item: item_id("bow"),
                state: ItemState::at(5)
            })
        );
        assert_eq!(tracker.state(&item_id("bow")), Some(ItemState::at(0)));
    }

    #[test]
    fn commands_on_unknown_items_are_refused() {
        let mut tracker = tracker();

        let result = tracker.apply(Command::Advance(item_id("hookshot")));

        assert_eq!(result, Err(CommandError::UnknownItem(item_id("hookshot"))));
    }

    #[test]
    fn reset_puts_every_item_back_to_its_start_state() {
        let mut tracker = tracker();
        tracker.apply(Command::Advance(item_id("bow"))).unwrap();

        tracker.apply(Command::Reset).unwrap();

        assert_eq!(tracker.state(&item_id("bow")), Some(ItemState::at(0)));
    }

    #[test]
    fn notes_keep_their_text_until_a_reset() {
        let mut tracker = tracker();
        let note = Identifier::parse("notes").unwrap();

        tracker
            .apply(Command::SetNote {
                note: note.clone(),
                text: "WotH: Deku Tree".to_string(),
            })
            .unwrap();
        let written = tracker.note(&note).to_string();
        tracker.apply(Command::Reset).unwrap();

        assert_eq!(written, "WotH: Deku Tree");
        assert_eq!(tracker.note(&note), "");
    }

    #[test]
    fn a_reloaded_pack_keeps_the_state_of_items_that_still_exist() {
        let mut previous = tracker();
        previous.apply(Command::Advance(item_id("bow"))).unwrap();
        previous
            .apply(Command::Advance(item_id("fire-arrow")))
            .unwrap();
        let edited = Tracker::new(vec![Game {
            id: oot(),
            name: "Ocarina of Time".to_string(),
            items: vec![toggle("bow"), toggle("ice-arrow")],
            hints: HintCatalog::empty(),
        }])
        .unwrap();

        let reloaded = edited.keeping_state_of(&previous);

        assert_eq!(reloaded.state(&item_id("bow")), Some(ItemState::at(1)));
        assert_eq!(
            reloaded.state(&item_id("ice-arrow")),
            Some(ItemState::at(0))
        );
        assert_eq!(reloaded.state(&item_id("fire-arrow")), None);
    }

    #[test]
    fn hints_are_written_marked_and_cleared() {
        let mut tracker = Tracker::new(vec![Game {
            id: oot(),
            name: "Ocarina of Time".to_string(),
            items: vec![toggle("bow")],
            hints: crate::hint::HintCatalog {
                kinds: vec![crate::hint::HintKind {
                    id: Identifier::parse("woth").unwrap(),
                    name: "Way of the Hero".to_string(),
                    fields: vec![crate::hint::HintField::Zone],
                }],
                zones: vec![crate::hint::Named {
                    id: Identifier::parse("deku-tree").unwrap(),
                    name: "Deku Tree".to_string(),
                }],
                goals: Vec::new(),
                locations: Vec::new(),
            },
        }])
        .unwrap();
        let slot = HintSlot {
            list: Identifier::parse("woth").unwrap(),
            index: 0,
        };
        let hint = Hint {
            game: oot(),
            kind: Identifier::parse("woth").unwrap(),
            values: vec![Some(crate::hint::HintValue::Entry(
                Identifier::parse("deku-tree").unwrap(),
            ))],
            note: String::new(),
            done: false,
        };

        tracker
            .apply(Command::SetHint {
                slot: slot.clone(),
                hint,
            })
            .unwrap();
        tracker
            .apply(Command::ToggleHintDone(slot.clone()))
            .unwrap();
        let marked = tracker.hint(&slot).map(|written| written.done);
        tracker.apply(Command::Reset).unwrap();

        assert_eq!(marked, Some(true));
        assert_eq!(tracker.hint(&slot), None);
    }

    #[test]
    fn the_same_game_cannot_be_opened_twice() {
        let game = Game {
            id: oot(),
            name: "Ocarina of Time".to_string(),
            items: Vec::new(),
            hints: HintCatalog::empty(),
        };

        let result = Tracker::new(vec![game.clone(), game]);

        assert_eq!(result, Err(TrackerError::DuplicateGame(oot())));
    }
}
