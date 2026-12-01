//! Items: a progression, with its cyclic rules (docs/04-modele-domaine.md §3).
//!
//! Marks arrive with ticket 2.1; the state already holds them so that saves and
//! the network format do not change then.

use crate::asset::AssetPath;
use crate::id::ItemId;
use std::fmt;

/// The state of one item. It is the same shape for every item, in memory, in
/// saves and on the network (docs/04-modele-domaine.md §3.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemState {
    /// 0 means "not obtained" for toggles and steps; a counter holds its value.
    pub progress: u32,
    /// One value index per mark of the item.
    pub marks: Vec<u32>,
}

impl ItemState {
    /// A state at `progress`, without marks.
    pub fn at(progress: u32) -> ItemState {
        ItemState {
            progress,
            marks: Vec::new(),
        }
    }
}

/// One step of a `steps` item, such as "Longshot" after "Hookshot".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub name: String,
    pub image: AssetPath,
    /// A short text drawn over the image, such as "30" for a bomb bag.
    pub text: Option<String>,
}

/// The steps of an item, in order. There is always at least one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Steps(Vec<Step>);

/// Why a list of steps cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepsError {
    Empty,
}

impl Steps {
    pub fn new(steps: Vec<Step>) -> Result<Steps, StepsError> {
        if steps.is_empty() {
            return Err(StepsError::Empty);
        }
        Ok(Steps(steps))
    }

    pub fn as_slice(&self) -> &[Step] {
        &self.0
    }

    /// The number of steps, which is also the highest progress.
    pub fn count(&self) -> u32 {
        // A pack cannot hold four billion steps; saturate rather than wrap.
        u32::try_from(self.0.len()).unwrap_or(u32::MAX)
    }
}

/// The bounds of a `counter` item, such as 0 to 100 Gold Skulltula Tokens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counter {
    min: u32,
    max: u32,
    step: u32,
}

/// Why counter bounds cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CounterError {
    MinAboveMax { min: u32, max: u32 },
    ZeroStep,
}

impl fmt::Display for CounterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CounterError::MinAboveMax { min, max } => {
                write!(formatter, "the minimum {min} is above the maximum {max}")
            }
            CounterError::ZeroStep => write!(formatter, "the step of a counter cannot be 0"),
        }
    }
}

impl Counter {
    pub fn with_bounds(min: u32, max: u32, step: u32) -> Result<Counter, CounterError> {
        if min > max {
            return Err(CounterError::MinAboveMax { min, max });
        }
        if step == 0 {
            return Err(CounterError::ZeroStep);
        }
        Ok(Counter { min, max, step })
    }

    pub fn min(&self) -> u32 {
        self.min
    }

    pub fn max(&self) -> u32 {
        self.max
    }

    pub fn step(&self) -> u32 {
        self.step
    }
}

/// How much of an item the player has (docs/04-modele-domaine.md §3.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progression {
    /// Obtained or not: progress 0 or 1.
    Toggle,
    /// Progress 0 (not obtained) to the number of steps.
    Steps(Steps),
    /// A value between the counter bounds.
    Counter(Counter),
}

/// An item as a game pack describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemDefinition {
    id: ItemId,
    name: String,
    image: AssetPath,
    progression: Progression,
    start: u32,
}

/// Why an item definition cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemDefinitionError {
    StartOutOfRange {
        start: u32,
        lowest: u32,
        highest: u32,
    },
}

impl fmt::Display for ItemDefinitionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ItemDefinitionError::StartOutOfRange {
                start,
                lowest,
                highest,
            } => write!(
                formatter,
                "the start state {start} is outside {lowest} to {highest}"
            ),
        }
    }
}

impl ItemDefinition {
    /// An item that starts at its lowest progress.
    pub fn new(
        id: ItemId,
        name: String,
        image: AssetPath,
        progression: Progression,
    ) -> ItemDefinition {
        let start: u32 = lowest_progress_of(&progression);
        ItemDefinition {
            id,
            name,
            image,
            progression,
            start,
        }
    }

    /// The same item, starting at `start` (the `default` key of a pack).
    pub fn starting_at(self, start: u32) -> Result<ItemDefinition, ItemDefinitionError> {
        let lowest: u32 = self.lowest_progress();
        let highest: u32 = self.highest_progress();
        if start < lowest || start > highest {
            return Err(ItemDefinitionError::StartOutOfRange {
                start,
                lowest,
                highest,
            });
        }
        Ok(ItemDefinition { start, ..self })
    }

    pub fn id(&self) -> &ItemId {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn image(&self) -> &AssetPath {
        &self.image
    }

    pub fn progression(&self) -> &Progression {
        &self.progression
    }

    pub fn lowest_progress(&self) -> u32 {
        lowest_progress_of(&self.progression)
    }

    pub fn highest_progress(&self) -> u32 {
        match &self.progression {
            Progression::Toggle => 1,
            Progression::Steps(steps) => steps.count(),
            Progression::Counter(counter) => counter.max(),
        }
    }

    pub fn initial_state(&self) -> ItemState {
        ItemState::at(self.start)
    }

    /// Whether `state` fits this item; states from the network are checked.
    pub fn accepts(&self, state: &ItemState) -> bool {
        state.progress >= self.lowest_progress() && state.progress <= self.highest_progress()
    }

    /// One step further; after the highest progress, back to the lowest.
    pub fn advance(&self, state: &ItemState) -> ItemState {
        let step: u32 = self.progress_step();
        let next: u32 = match state.progress.checked_add(step) {
            Some(value) if value <= self.highest_progress() => value,
            Some(_) | None => self.lowest_progress(),
        };
        ItemState {
            progress: next,
            marks: state.marks.clone(),
        }
    }

    /// One step back; before the lowest progress, on to the highest.
    pub fn retreat(&self, state: &ItemState) -> ItemState {
        let step: u32 = self.progress_step();
        let previous: u32 = match state.progress.checked_sub(step) {
            Some(value) if value >= self.lowest_progress() => value,
            Some(_) | None => self.highest_progress(),
        };
        ItemState {
            progress: previous,
            marks: state.marks.clone(),
        }
    }

    /// The step shown for `state`: none while a `steps` item is not obtained.
    pub fn current_step(&self, state: &ItemState) -> Option<&Step> {
        match &self.progression {
            Progression::Steps(steps) => {
                let index: usize = usize::try_from(state.progress).ok()?.checked_sub(1)?;
                steps.as_slice().get(index)
            }
            Progression::Toggle | Progression::Counter(_) => None,
        }
    }

    /// Whether the player has the item at all.
    pub fn is_obtained(&self, state: &ItemState) -> bool {
        match &self.progression {
            Progression::Toggle | Progression::Steps(_) => state.progress > 0,
            Progression::Counter(counter) => state.progress > counter.min(),
        }
    }

    fn progress_step(&self) -> u32 {
        match &self.progression {
            Progression::Toggle | Progression::Steps(_) => 1,
            Progression::Counter(counter) => counter.step(),
        }
    }
}

fn lowest_progress_of(progression: &Progression) -> u32 {
    match progression {
        Progression::Toggle | Progression::Steps(_) => 0,
        Progression::Counter(counter) => counter.min(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{GameId, Identifier, PackId};

    fn item_id(name: &str) -> ItemId {
        ItemId::new(
            GameId::new(Identifier::parse("oot").unwrap()),
            Identifier::parse(name).unwrap(),
        )
    }

    fn image(name: &str) -> AssetPath {
        AssetPath::new(
            PackId::new(Identifier::parse("oot-standard").unwrap()),
            format!("games/oot/images/{name}.png"),
        )
    }

    fn toggle() -> ItemDefinition {
        ItemDefinition::new(
            item_id("fire-arrow"),
            "Fire Arrow".to_string(),
            image("fire-arrow"),
            Progression::Toggle,
        )
    }

    fn hookshot() -> ItemDefinition {
        let steps = Steps::new(vec![
            Step {
                name: "Hookshot".to_string(),
                image: image("hookshot"),
                text: None,
            },
            Step {
                name: "Longshot".to_string(),
                image: image("longshot"),
                text: None,
            },
        ])
        .unwrap();
        ItemDefinition::new(
            item_id("hookshot"),
            "Hookshot".to_string(),
            image("hookshot"),
            Progression::Steps(steps),
        )
    }

    fn skulltulas() -> ItemDefinition {
        ItemDefinition::new(
            item_id("gold-skulltula"),
            "Gold Skulltula Token".to_string(),
            image("gold-skulltula"),
            Progression::Counter(Counter::with_bounds(0, 100, 1).unwrap()),
        )
    }

    #[test]
    fn a_toggle_cycles_between_missing_and_obtained() {
        let item = toggle();
        let missing = item.initial_state();

        let obtained = item.advance(&missing);
        let missing_again = item.advance(&obtained);

        assert_eq!(obtained.progress, 1);
        assert_eq!(missing_again.progress, 0);
    }

    #[test]
    fn clicking_twice_upgrades_hookshot_to_longshot() {
        let item = hookshot();

        let state = item.advance(&item.advance(&item.initial_state()));

        assert_eq!(item.current_step(&state).unwrap().name, "Longshot");
    }

    #[test]
    fn advancing_past_the_last_step_goes_back_to_missing() {
        let item = hookshot();

        let state = item.advance(&ItemState::at(2));

        assert_eq!(state.progress, 0);
        assert_eq!(item.current_step(&state), None);
    }

    #[test]
    fn retreating_from_missing_goes_to_the_last_step() {
        let item = hookshot();

        let state = item.retreat(&item.initial_state());

        assert_eq!(state.progress, 2);
    }

    #[test]
    fn a_counter_cycles_between_its_bounds() {
        let item = skulltulas();

        let below_zero = item.retreat(&ItemState::at(0));
        let above_max = item.advance(&ItemState::at(100));

        assert_eq!(below_zero.progress, 100);
        assert_eq!(above_max.progress, 0);
    }

    #[test]
    fn a_counter_moves_by_its_step() {
        let counter = Counter::with_bounds(0, 10, 5).unwrap();
        let item = ItemDefinition::new(
            item_id("coins"),
            "Coins".to_string(),
            image("coins"),
            Progression::Counter(counter),
        );

        let state = item.advance(&ItemState::at(5));

        assert_eq!(state.progress, 10);
    }

    #[test]
    fn a_counter_is_obtained_above_its_minimum() {
        let item = skulltulas();

        assert!(!item.is_obtained(&ItemState::at(0)));
        assert!(item.is_obtained(&ItemState::at(1)));
    }

    #[test]
    fn an_item_can_start_obtained() {
        let item = toggle().starting_at(1).unwrap();

        assert_eq!(item.initial_state().progress, 1);
    }

    #[test]
    fn an_item_cannot_start_outside_its_progression() {
        let result = toggle().starting_at(2);

        assert_eq!(
            result,
            Err(ItemDefinitionError::StartOutOfRange {
                start: 2,
                lowest: 0,
                highest: 1
            })
        );
    }

    #[test]
    fn states_outside_the_progression_are_refused() {
        let item = hookshot();

        assert!(item.accepts(&ItemState::at(2)));
        assert!(!item.accepts(&ItemState::at(3)));
    }

    #[test]
    fn steps_cannot_be_empty() {
        assert_eq!(Steps::new(Vec::new()), Err(StepsError::Empty));
    }

    #[test]
    fn counter_bounds_are_checked() {
        assert_eq!(
            Counter::with_bounds(5, 1, 1),
            Err(CounterError::MinAboveMax { min: 5, max: 1 })
        );
        assert_eq!(Counter::with_bounds(0, 1, 0), Err(CounterError::ZeroStep));
    }
}
