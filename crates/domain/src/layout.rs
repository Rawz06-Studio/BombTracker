//! Layouts: how items are placed, as a tree of rows, columns and grids
//! (docs/04-modele-domaine.md §6). A layout holds no state: it reads the
//! tracker state and the renderer turns its clicks into commands.

use crate::asset::Image;
use crate::id::{GameId, Identifier, ItemId, LayoutId};
use crate::item::{ItemDefinition, ItemState, Progression};
use crate::placement::Adjustment;
use crate::tracker::Tracker;

/// A layout of a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub id: LayoutId,
    pub name: String,
    /// The theme of the pack this layout uses; the standard theme if absent.
    pub theme: Option<Identifier>,
    pub body: LayoutBody,
}

impl Layout {
    /// Every top-level node: the content, or what the slots hold.
    pub fn nodes(&self) -> Vec<&LayoutNode> {
        match &self.body {
            LayoutBody::Flow { content, .. } => content.iter().collect(),
            LayoutBody::Placed { places, .. } => places.iter().map(|place| &place.node).collect(),
        }
    }

    /// The image drawn behind the layout, if any.
    pub fn background(&self) -> Option<&Background> {
        match &self.body {
            LayoutBody::Flow { background, .. } => background.as_ref(),
            LayoutBody::Placed { background, .. } => Some(background),
        }
    }
}

/// What a layout shows (docs/05-format-packs.md §6.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutBody {
    /// Rows, columns and grids, drawn over the background image if any.
    Flow {
        background: Option<Background>,
        content: Vec<LayoutNode>,
    },
    /// Nodes put in the named slots of a background image.
    Placed {
        background: Background,
        places: Vec<Place>,
    },
}

/// An image drawn behind a layout, at its own size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Background {
    pub image: Image,
    /// The size of the whole image, in its pixels.
    pub width: u32,
    pub height: u32,
    /// The edges not shown (docs/05-format-packs.md §6.6).
    pub crop: Crop,
}

impl Background {
    /// The width shown: the image without its cropped edges.
    pub fn visible_width(&self) -> u32 {
        self.width
            .saturating_sub(self.crop.left)
            .saturating_sub(self.crop.right)
    }

    /// The height shown: the image without its cropped edges.
    pub fn visible_height(&self) -> u32 {
        self.height
            .saturating_sub(self.crop.top)
            .saturating_sub(self.crop.bottom)
    }
}

/// Pixels taken off each edge of a background image, to put another layout
/// against it without its frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Crop {
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
    pub left: u32,
}

impl Crop {
    /// Nothing cropped.
    pub const NONE: Crop = Crop {
        top: 0,
        right: 0,
        bottom: 0,
        left: 0,
    };
}

/// A rectangle of a background image, in pixels of the image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotArea {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// One node put in a named slot of the background.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub slot: Identifier,
    pub area: SlotArea,
    pub node: LayoutNode,
    /// How the slot fine-tunes the text and marks of the item put in it.
    pub adjustments: SlotAdjustments,
}

/// Relative changes a slot makes to the placements of its item
/// (docs/05-format-packs.md §6.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlotAdjustments {
    pub text: Option<Adjustment>,
    /// By mark name.
    pub marks: Vec<(Identifier, Adjustment)>,
}

impl SlotAdjustments {
    pub fn none() -> SlotAdjustments {
        SlotAdjustments {
            text: None,
            marks: Vec::new(),
        }
    }

    pub fn for_mark(&self, mark: &Identifier) -> Option<&Adjustment> {
        self.marks
            .iter()
            .find(|(name, _)| name == mark)
            .map(|(_, adjustment)| adjustment)
    }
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
    /// A decorative image.
    Image(ImageNode),
    /// A text or an image that opens a web page.
    Link(LinkNode),
    /// A free text the player writes, kept with the state.
    Note(NoteNode),
    /// Items that open under a trigger item (the old sub-menus).
    Popup(PopupNode),
    /// A list of hints (docs/05-format-packs.md §6.2).
    Hints(HintsNode),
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

/// An item, the theme style it uses and what each input does on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemNode {
    pub item: ItemId,
    pub style: Option<Identifier>,
    pub actions: ItemActions,
}

/// What an input does on an item (docs/04-modele-domaine.md §3.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Advance,
    Retreat,
    /// The next value of the item's first mark.
    CycleMark,
    /// The previous value of the item's first mark.
    CycleMarkBack,
    /// What the wheel does: a counter counts, an item with a mark changes
    /// its mark, any other item stays as it is (it is not turned on or off
    /// by mistake while scrolling).
    ScrollForward,
    ScrollBack,
    /// Opens or closes the popup of this item.
    TogglePopup,
    Nothing,
}

/// The action of each input on one item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ItemActions {
    pub left_click: Action,
    pub right_click: Action,
    pub middle_click: Action,
    pub wheel_up: Action,
    pub wheel_down: Action,
}

impl ItemActions {
    /// Left advances, right goes back, middle cycles the first mark and the
    /// wheel scrolls (see [`Action::ScrollForward`]).
    pub fn standard() -> ItemActions {
        ItemActions {
            left_click: Action::Advance,
            right_click: Action::Retreat,
            middle_click: Action::CycleMark,
            wheel_up: Action::ScrollForward,
            wheel_down: Action::ScrollBack,
        }
    }
}

impl Action {
    /// The action this one comes down to on `definition`: the wheel
    /// actions become a step of a counter, a change of mark or nothing.
    pub fn on_item(self, definition: &ItemDefinition) -> Action {
        let counter: bool = matches!(definition.progression(), Progression::Counter(_));
        let has_mark: bool = !definition.marks().is_empty();
        match self {
            Action::ScrollForward if counter => Action::Advance,
            Action::ScrollBack if counter => Action::Retreat,
            Action::ScrollForward if has_mark => Action::CycleMark,
            Action::ScrollBack if has_mark => Action::CycleMarkBack,
            Action::ScrollForward | Action::ScrollBack => Action::Nothing,
            Action::Advance
            | Action::Retreat
            | Action::CycleMark
            | Action::CycleMarkBack
            | Action::TogglePopup
            | Action::Nothing => self,
        }
    }
}

/// A decorative image, at its size in logical units or the theme item size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageNode {
    pub image: Image,
    pub size: Option<u32>,
}

/// What a link shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkLabel {
    Text(String),
    Image(Image),
}

/// A link to a web page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkNode {
    pub label: LinkLabel,
    /// Always `http://` or `https://`.
    pub url: String,
}

/// A free text zone; `note` names it in the state, `lines` sets its height.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteNode {
    pub note: Identifier,
    pub lines: u32,
    /// In logical units: a layout keeps its size (docs/05-format-packs.md §6.5).
    pub width: u32,
}

/// A hint list: its lines keep the hints the player writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintsNode {
    /// Names the list in the state: two nodes with the same list show the
    /// same hints.
    pub list: Identifier,
    /// The game whose hint kinds and lists the hints use.
    pub game: GameId,
    /// The kinds a line can hold; the first one is chosen by default.
    pub kinds: Vec<Identifier>,
    pub lines: HintLines,
    /// In logical units: a layout keeps its size (docs/05-format-packs.md §6.5).
    pub width: u32,
}

/// The lines of a hint list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HintLines {
    /// Up to this many hints, written freely.
    Free(u32),
    /// One line per location, written in the layout: Always hints, where
    /// only the item is left to fill.
    Locations(Vec<Identifier>),
}

impl HintLines {
    pub fn count(&self) -> u32 {
        match self {
            HintLines::Free(count) => *count,
            HintLines::Locations(locations) => u32::try_from(locations.len()).unwrap_or(u32::MAX),
        }
    }
}

/// Items shown under `trigger` while its popup is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PopupNode {
    pub trigger: ItemNode,
    pub content: Vec<LayoutNode>,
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
    /// Where children sit across the container; `None` takes the default:
    /// centred in a row, at the start of a column.
    pub align: Option<Align>,
    pub children: Vec<LayoutNode>,
}

/// Where the children of a row or a column sit across it: vertically in a
/// row, horizontally in a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::asset::AssetPath;
    use crate::id::{GameId, PackId};
    use crate::item::{Counter, Mark, MarkValue};

    fn item(name: &str, progression: Progression) -> ItemDefinition {
        let id = ItemId::new(
            GameId::new(Identifier::parse("oot").unwrap()),
            Identifier::parse(name).unwrap(),
        );
        let image = Image::whole(AssetPath::new(
            PackId::new(Identifier::parse("oot").unwrap()),
            format!("images/{name}.png"),
        ));
        ItemDefinition::new(id, name.to_string(), image, progression)
    }

    fn with_dungeon(definition: ItemDefinition) -> ItemDefinition {
        let value = MarkValue {
            id: Identifier::parse("forest").unwrap(),
            label: "FOREST".to_string(),
            image: None,
        };
        let mark = Mark::new(Identifier::parse("dungeon").unwrap(), vec![value]).unwrap();
        definition.with_marks(vec![mark]).unwrap()
    }

    #[test]
    fn the_wheel_counts_on_a_counter() {
        let skulls = item(
            "gold-skulltula",
            Progression::Counter(Counter::with_bounds(0, 100, 1).unwrap()),
        );

        assert_eq!(Action::ScrollForward.on_item(&skulls), Action::Advance);
        assert_eq!(Action::ScrollBack.on_item(&skulls), Action::Retreat);
    }

    #[test]
    fn the_wheel_changes_the_mark_of_an_item_with_a_mark() {
        let medallion = with_dungeon(item("forest-medallion", Progression::Toggle));

        assert_eq!(Action::ScrollForward.on_item(&medallion), Action::CycleMark);
        assert_eq!(
            Action::ScrollBack.on_item(&medallion),
            Action::CycleMarkBack
        );
        assert_eq!(Action::Advance.on_item(&medallion), Action::Advance);
    }

    #[test]
    fn the_wheel_does_not_turn_an_item_on_or_off() {
        let bow = item("bow", Progression::Toggle);

        assert_eq!(Action::ScrollForward.on_item(&bow), Action::Nothing);
        assert_eq!(Action::ScrollBack.on_item(&bow), Action::Nothing);
    }
}
