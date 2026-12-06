//! Items: a progression plus cyclic marks (docs/04-modele-domaine.md §3).

use crate::asset::Image;
use crate::id::{Identifier, ItemId};
use crate::placement::Placement;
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
    pub image: Image,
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

/// One value a mark can take, such as `forest` shown as "FOR".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkValue {
    pub id: Identifier,
    /// Shown under the item unless empty.
    pub label: String,
    /// Drawn over the item, such as a check mark.
    pub image: Option<Image>,
}

/// Extra information that cycles through a list of values, such as the
/// dungeon of a medallion. The first value means "nothing yet".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    name: Identifier,
    values: Vec<MarkValue>,
    /// Where its label or image is drawn.
    show: Placement,
}

/// Why a mark cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkError {
    NoValues,
}

impl Mark {
    pub fn new(name: Identifier, values: Vec<MarkValue>) -> Result<Mark, MarkError> {
        if values.is_empty() {
            return Err(MarkError::NoValues);
        }
        Ok(Mark {
            name,
            values,
            show: Placement::standard_mark(),
        })
    }

    /// The same mark, drawn at `show`.
    pub fn shown_at(self, show: Placement) -> Mark {
        Mark { show, ..self }
    }

    pub fn name(&self) -> &Identifier {
        &self.name
    }

    pub fn show(&self) -> Placement {
        self.show
    }

    pub fn values(&self) -> &[MarkValue] {
        &self.values
    }

    fn value_count(&self) -> u32 {
        u32::try_from(self.values.len()).unwrap_or(u32::MAX)
    }
}

/// The highest value of a counter: fixed, or chosen by the value of a mark
/// (5 small keys in a vanilla dungeon, 6 in its Master Quest version).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CounterMax {
    Fixed(u32),
    ByMark { mark: usize, maxima: Vec<u32> },
}

/// The bounds of a `counter` item, such as 0 to 100 Gold Skulltula Tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counter {
    min: u32,
    max: CounterMax,
    step: u32,
    /// At its minimum, the counter still looks obtained and shows its value
    /// (Gold Skulltula Tokens), instead of being dimmed without a number.
    shows_min: bool,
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
        Ok(Counter {
            min,
            max: CounterMax::Fixed(max),
            step,
            shows_min: false,
        })
    }

    /// A counter whose maximum is `maxima[i]` while mark `mark` is on value `i`.
    pub fn with_max_by_mark(
        min: u32,
        mark: usize,
        maxima: Vec<u32>,
        step: u32,
    ) -> Result<Counter, CounterError> {
        if let Some(lowest_max) = maxima.iter().min()
            && min > *lowest_max
        {
            return Err(CounterError::MinAboveMax {
                min,
                max: *lowest_max,
            });
        }
        if step == 0 {
            return Err(CounterError::ZeroStep);
        }
        Ok(Counter {
            min,
            max: CounterMax::ByMark { mark, maxima },
            step,
            shows_min: false,
        })
    }

    /// The same counter, looking obtained and showing its value at its
    /// minimum too.
    pub fn showing_min(self) -> Counter {
        Counter {
            shows_min: true,
            ..self
        }
    }

    pub fn min(&self) -> u32 {
        self.min
    }

    pub fn shows_min(&self) -> bool {
        self.shows_min
    }

    pub fn max(&self) -> &CounterMax {
        &self.max
    }

    /// The maximum while the item's marks are `marks`.
    pub fn max_for(&self, marks: &[u32]) -> u32 {
        match &self.max {
            CounterMax::Fixed(max) => *max,
            CounterMax::ByMark { mark, maxima } => marks
                .get(*mark)
                .and_then(|value| usize::try_from(*value).ok())
                .and_then(|index| maxima.get(index))
                .copied()
                .unwrap_or(self.min),
        }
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
    image: Image,
    progression: Progression,
    marks: Vec<Mark>,
    start: u32,
    /// Where the step or counter text is drawn.
    text: Placement,
}

/// Why an item definition cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemDefinitionError {
    StartOutOfRange {
        start: u32,
        lowest: u32,
        highest: u32,
    },
    /// The counter maximum follows a mark the item does not have, or does
    /// not give a maximum for each of its values.
    CounterMarkMismatch,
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
            ItemDefinitionError::CounterMarkMismatch => write!(
                formatter,
                "the counter maximum must give a value for each value of one mark"
            ),
        }
    }
}

impl ItemDefinition {
    /// An item that starts at its lowest progress.
    pub fn new(id: ItemId, name: String, image: Image, progression: Progression) -> ItemDefinition {
        let start: u32 = lowest_progress_of(&progression);
        ItemDefinition {
            id,
            name,
            image,
            progression,
            marks: Vec::new(),
            start,
            text: Placement::standard_text(),
        }
    }

    /// The same item, with its text drawn at `text`.
    pub fn with_text_at(self, text: Placement) -> ItemDefinition {
        ItemDefinition { text, ..self }
    }

    pub fn text_placement(&self) -> Placement {
        self.text
    }

    /// The same item, with `marks`.
    pub fn with_marks(self, marks: Vec<Mark>) -> Result<ItemDefinition, ItemDefinitionError> {
        if let Progression::Counter(counter) = &self.progression
            && let CounterMax::ByMark { mark, maxima } = counter.max()
        {
            let value_count: Option<usize> = marks.get(*mark).map(|found| found.values().len());
            if value_count != Some(maxima.len()) {
                return Err(ItemDefinitionError::CounterMarkMismatch);
            }
        }
        Ok(ItemDefinition { marks, ..self })
    }

    /// The same item, starting at `start` (the `default` key of a pack).
    pub fn starting_at(self, start: u32) -> Result<ItemDefinition, ItemDefinitionError> {
        let lowest: u32 = self.lowest_progress();
        let highest: u32 = self.highest_progress(&self.initial_state());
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

    pub fn image(&self) -> &Image {
        &self.image
    }

    pub fn progression(&self) -> &Progression {
        &self.progression
    }

    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    pub fn lowest_progress(&self) -> u32 {
        lowest_progress_of(&self.progression)
    }

    /// The highest progress while the item is in `state`: a counter maximum
    /// may depend on a mark.
    pub fn highest_progress(&self, state: &ItemState) -> u32 {
        match &self.progression {
            Progression::Toggle => 1,
            Progression::Steps(steps) => steps.count(),
            Progression::Counter(counter) => counter.max_for(&state.marks),
        }
    }

    pub fn initial_state(&self) -> ItemState {
        ItemState {
            progress: self.start,
            marks: vec![0; self.marks.len()],
        }
    }

    /// Whether `state` fits this item; states from the network are checked.
    pub fn accepts(&self, state: &ItemState) -> bool {
        let marks_fit: bool = state.marks.len() == self.marks.len()
            && self
                .marks
                .iter()
                .zip(&state.marks)
                .all(|(mark, value)| *value < mark.value_count());
        marks_fit
            && state.progress >= self.lowest_progress()
            && state.progress <= self.highest_progress(state)
    }

    /// The next value of mark `mark`, cyclic. A progress above a new counter
    /// maximum is brought down to it.
    pub fn cycle_mark(&self, state: &ItemState, mark: usize) -> ItemState {
        let mut marks: Vec<u32> = state.marks.clone();
        if let (Some(definition), Some(value)) = (self.marks.get(mark), marks.get_mut(mark)) {
            let next: u32 = value.saturating_add(1);
            *value = if next < definition.value_count() {
                next
            } else {
                0
            };
        }
        let mut next_state: ItemState = ItemState {
            progress: state.progress,
            marks,
        };
        next_state.progress = next_state.progress.min(self.highest_progress(&next_state));
        next_state
    }

    /// The previous value of mark `mark`, cyclic: before the first value
    /// comes the last one.
    pub fn cycle_mark_back(&self, state: &ItemState, mark: usize) -> ItemState {
        let mut marks: Vec<u32> = state.marks.clone();
        if let (Some(definition), Some(value)) = (self.marks.get(mark), marks.get_mut(mark)) {
            *value = match value.checked_sub(1) {
                Some(previous) => previous,
                None => definition.value_count().saturating_sub(1),
            };
        }
        let mut previous_state: ItemState = ItemState {
            progress: state.progress,
            marks,
        };
        previous_state.progress = previous_state
            .progress
            .min(self.highest_progress(&previous_state));
        previous_state
    }

    /// The value of mark `mark` in `state`.
    pub fn mark_value(&self, state: &ItemState, mark: usize) -> Option<&MarkValue> {
        let index: usize = usize::try_from(*state.marks.get(mark)?).ok()?;
        self.marks.get(mark)?.values().get(index)
    }

    /// One step further; after the highest progress, back to the lowest.
    pub fn advance(&self, state: &ItemState) -> ItemState {
        let step: u32 = self.progress_step();
        let next: u32 = match state.progress.checked_add(step) {
            Some(value) if value <= self.highest_progress(state) => value,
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
            Some(_) | None => self.highest_progress(state),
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
            Progression::Counter(counter) => counter.shows_min() || state.progress > counter.min(),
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
    use crate::asset::AssetPath;
    use crate::id::{GameId, Identifier, PackId};

    fn item_id(name: &str) -> ItemId {
        ItemId::new(
            GameId::new(Identifier::parse("oot").unwrap()),
            Identifier::parse(name).unwrap(),
        )
    }

    fn image(name: &str) -> Image {
        Image::whole(AssetPath::new(
            PackId::new(Identifier::parse("oot-standard").unwrap()),
            format!("games/oot/images/{name}.png"),
        ))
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
    fn a_counter_maximum_can_follow_a_mark() {
        let mode = Mark::new(
            Identifier::parse("mode").unwrap(),
            vec![
                MarkValue {
                    id: Identifier::parse("vanilla").unwrap(),
                    label: "vanilla".to_string(),
                    image: None,
                },
                MarkValue {
                    id: Identifier::parse("mq").unwrap(),
                    label: "MQ".to_string(),
                    image: None,
                },
            ],
        )
        .unwrap();
        let keys = ItemDefinition::new(
            item_id("forest-small-key"),
            "Forest Small Key".to_string(),
            image("forest-small-key"),
            Progression::Counter(Counter::with_max_by_mark(0, 0, vec![5, 6], 1).unwrap()),
        )
        .with_marks(vec![mode])
        .unwrap();

        let vanilla_full = ItemState {
            progress: 5,
            marks: vec![0],
        };
        let master_quest = keys.cycle_mark(&vanilla_full, 0);

        assert_eq!(keys.advance(&vanilla_full).progress, 0);
        assert_eq!(keys.advance(&master_quest).progress, 6);
        assert_eq!(keys.mark_value(&master_quest, 0).unwrap().label, "MQ");
    }

    #[test]
    fn a_lower_maximum_brings_the_progress_down() {
        let mode = Mark::new(
            Identifier::parse("mode").unwrap(),
            vec![
                MarkValue {
                    id: Identifier::parse("mq").unwrap(),
                    label: "MQ".to_string(),
                    image: None,
                },
                MarkValue {
                    id: Identifier::parse("vanilla").unwrap(),
                    label: "vanilla".to_string(),
                    image: None,
                },
            ],
        )
        .unwrap();
        let keys = ItemDefinition::new(
            item_id("forest-small-key"),
            "Forest Small Key".to_string(),
            image("forest-small-key"),
            Progression::Counter(Counter::with_max_by_mark(0, 0, vec![6, 5], 1).unwrap()),
        )
        .with_marks(vec![mode])
        .unwrap();

        let state = keys.cycle_mark(
            &ItemState {
                progress: 6,
                marks: vec![0],
            },
            0,
        );

        assert_eq!(state.progress, 5);
    }

    #[test]
    fn marks_cycle_back_to_their_first_value() {
        let dungeon = Mark::new(
            Identifier::parse("dungeon").unwrap(),
            vec![
                MarkValue {
                    id: Identifier::parse("unknown").unwrap(),
                    label: "?".to_string(),
                    image: None,
                },
                MarkValue {
                    id: Identifier::parse("forest").unwrap(),
                    label: "FOR".to_string(),
                    image: None,
                },
            ],
        )
        .unwrap();
        let medallion = toggle().with_marks(vec![dungeon]).unwrap();

        let once = medallion.cycle_mark(&medallion.initial_state(), 0);
        let twice = medallion.cycle_mark(&once, 0);

        assert_eq!(medallion.mark_value(&once, 0).unwrap().label, "FOR");
        assert_eq!(twice.marks, vec![0]);
        assert!(!medallion.accepts(&ItemState::at(1)));
    }

    fn medallion() -> ItemDefinition {
        let values: Vec<MarkValue> = ["unknown", "forest", "fire"]
            .into_iter()
            .map(|id| MarkValue {
                id: Identifier::parse(id).unwrap(),
                label: id.to_string(),
                image: None,
            })
            .collect();
        let dungeon = Mark::new(Identifier::parse("dungeon").unwrap(), values).unwrap();
        toggle().with_marks(vec![dungeon]).unwrap()
    }

    #[test]
    fn marks_go_back_from_the_first_value_to_the_last() {
        let medallion = medallion();

        let last = medallion.cycle_mark_back(&medallion.initial_state(), 0);
        let before_last = medallion.cycle_mark_back(&last, 0);

        assert_eq!(last.marks, vec![2]);
        assert_eq!(before_last.marks, vec![1]);
    }

    #[test]
    fn a_counter_showing_its_minimum_looks_obtained_at_zero() {
        let dimmed = skulltulas();
        let lit = ItemDefinition::new(
            item_id("gold-skulltula"),
            "Gold Skulltula Token".to_string(),
            image("gold-skulltula"),
            Progression::Counter(Counter::with_bounds(0, 100, 1).unwrap().showing_min()),
        );

        assert!(!dimmed.is_obtained(&dimmed.initial_state()));
        assert!(lit.is_obtained(&lit.initial_state()));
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
