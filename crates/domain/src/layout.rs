//! Layouts: how items are placed, as a tree of rows, columns and grids
//! (docs/04-modele-domaine.md §6). A layout holds no state: it reads the
//! tracker state and the renderer turns its clicks into commands.

use crate::id::{Identifier, ItemId, LayoutId};
use crate::item::{ItemDefinition, ItemState};
use crate::tracker::Tracker;

/// A layout of a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub id: LayoutId,
    pub name: String,
    /// The theme of the pack this layout uses; the standard theme if absent.
    pub theme: Option<Identifier>,
    pub content: Vec<LayoutNode>,
}

/// One node of a layout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutNode {
    /// Children side by side.
    Row(Container),
    /// Children one under the other.
    Column(Container),
    /// Children in a grid of a fixed number of columns.
    Grid(Grid),
    /// One item.
    Item(ItemNode),
    /// A fixed text, such as a section title.
    Text(TextNode),
    /// An empty space of this size, in logical units.
    Spacer(u32),
    /// A node shown only while the condition holds (`visible_if`).
    When(Box<Condition>, Box<LayoutNode>),
}

/// A condition on the tracker state (docs/05-format-packs.md §6.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Condition {
    /// The item's progress is at least `at_least`; `None` means obtained.
    Item {
        item: ItemId,
        at_least: Option<u32>,
    },
    /// Mark number `mark` of the item is on value number `value`.
    Mark {
        item: ItemId,
        mark: usize,
        value: u32,
    },
    Not(Box<Condition>),
    All(Vec<Condition>),
    Any(Vec<Condition>),
}

impl Condition {
    /// Whether the condition holds now. An item that no open game defines
    /// never satisfies a condition.
    pub fn holds(&self, tracker: &Tracker) -> bool {
        match self {
            Condition::Item { item, at_least } => {
                let (Some(definition), Some(state)) =
                    (tracker.definition(item), tracker.state(item))
                else {
                    return false;
                };
                match at_least {
                    Some(minimum) => state.progress >= *minimum,
                    None => is_obtained(definition, &state),
                }
            }
            Condition::Mark { item, mark, value } => tracker
                .state(item)
                .and_then(|state| state.marks.get(*mark).copied())
                .is_some_and(|current| current == *value),
            Condition::Not(condition) => !condition.holds(tracker),
            Condition::All(conditions) => {
                conditions.iter().all(|condition| condition.holds(tracker))
            }
            Condition::Any(conditions) => {
                conditions.iter().any(|condition| condition.holds(tracker))
            }
        }
    }
}

fn is_obtained(definition: &ItemDefinition, state: &ItemState) -> bool {
    definition.is_obtained(state)
}

/// An item, and the theme style it uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemNode {
    pub item: ItemId,
    pub style: Option<Identifier>,
}

/// A fixed text, and the theme style it uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextNode {
    pub text: String,
    pub style: Option<Identifier>,
}

/// The children of a row or a column.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Container {
    /// Space between children, in logical units; `None` takes the theme's.
    pub gap: Option<u32>,
    pub children: Vec<LayoutNode>,
}

/// The children of a grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    columns: u32,
    pub gap: Option<u32>,
    pub children: Vec<LayoutNode>,
}

/// Why a grid cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GridError {
    NoColumns,
}

impl Grid {
    pub fn new(
        columns: u32,
        gap: Option<u32>,
        children: Vec<LayoutNode>,
    ) -> Result<Grid, GridError> {
        if columns == 0 {
            return Err(GridError::NoColumns);
        }
        Ok(Grid {
            columns,
            gap,
            children,
        })
    }

    pub fn columns(&self) -> u32 {
        self.columns
    }
}
