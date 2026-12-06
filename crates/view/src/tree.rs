//! The view tree sent to the renderer. Its TypeScript types are generated
//! from these structures (docs/06-architecture.md §4.1).

use serde::{Deserialize, Serialize};
use tsify::Tsify;

/// Where the children of a row or a column sit across it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Start,
    Center,
    End,
}

/// What the renderer draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ViewTree {
    /// The zones of the window: splits of panes, each pane showing a layout.
    pub root: ViewNode,
    /// The background of the window, the one of the first layout.
    pub background: String,
    /// The pack fonts the tree uses, to load before drawing.
    pub fonts: Vec<FontFace>,
    /// Whether layouts can be moved and hidden right now.
    pub arranging: bool,
    /// How big the tracker is drawn, in percent: 100, 150 or 200. Layouts
    /// keep their size otherwise, and the window follows the tracker
    /// (docs/05-format-packs.md §6.5).
    pub zoom: u32,
    /// The zooms the player can choose, in percent.
    pub zooms: Vec<u32>,
    pub can_undo: bool,
    pub can_redo: bool,
    /// Every layout of the loaded packs, for the Layouts menu.
    pub layouts: Vec<LayoutEntry>,
    /// The presets of the loaded packs, for the Presets menu.
    pub presets: Vec<PresetEntry>,
}

/// A ready-made composition the player can switch to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct PresetEntry {
    /// `pack/preset`, sent back with inputs.
    pub id: String,
    pub name: String,
}

/// A layout the player can show, hide, add or remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct LayoutEntry {
    /// `pack/layout`, sent back with inputs.
    pub id: String,
    pub name: String,
    /// In the composition, shown or hidden.
    pub in_composition: bool,
    pub hidden: bool,
}

/// The direction of a split of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum SplitDirection {
    Row,
    Column,
}

/// A font file of a pack and the family name the tree refers to it by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct FontFace {
    pub family: String,
    pub file: AssetRef,
}

/// How a text is drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct TextLook {
    /// A family of `fonts`, or the system font when absent.
    pub family: Option<String>,
    pub size: u32,
    pub color: String,
}

/// One node. `key` stays the same from one render to the next, so the
/// renderer only touches the elements that changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ViewNode {
    pub key: String,
    pub kind: ViewKind,
    pub children: Vec<ViewNode>,
}

/// What a node is, with everything needed to draw it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Tsify)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ViewKind {
    Row {
        gap: u32,
        align: Align,
    },
    Column {
        gap: u32,
        align: Align,
    },
    /// `columns` absent: as many columns of `item_size` as the width allows.
    Grid {
        columns: u32,
        gap: u32,
        item_size: u32,
    },
    Item(Box<ItemView>),
    Text {
        text: String,
        look: TextLook,
    },
    Spacer {
        size: u32,
    },
    Image {
        image: AssetRef,
        size: u32,
    },
    /// A web link; `text` or `image` is set.
    Link {
        url: String,
        text: Option<String>,
        image: Option<AssetRef>,
        size: u32,
        look: TextLook,
    },
    /// A free text zone; the renderer sends its text back with `note`.
    Note {
        note: String,
        text: String,
        lines: u32,
        /// In logical units.
        width: u32,
        look: TextLook,
    },
    /// A hint list: one row per line, written or not. The editor needs the
    /// game's lists, given by `hintCatalog` of the engine.
    Hints {
        list: String,
        game: String,
        kinds: Vec<HintKindView>,
        /// The headers of the table: one per field of the first kind
        /// (docs/07-interface.md §3.5).
        columns: Vec<String>,
        rows: Vec<HintRowView>,
        /// In logical units.
        width: u32,
        look: TextLook,
    },
    /// Zones of the window side by side or one under the other, each at the
    /// size of its layouts.
    Split {
        direction: SplitDirection,
    },
    /// A zone showing one layout; its only child is the layout's content.
    Pane {
        layout: String,
        name: String,
        background: String,
        pixelated: bool,
    },
    /// A layout drawn over a background image of `width` x `height`
    /// pixels; its children are `Slot`s.
    Board {
        image: AssetRef,
        /// The size shown, without the cropped edges.
        width: u32,
        height: u32,
        /// The whole image and where the part shown starts in it.
        image_width: u32,
        image_height: u32,
        crop_left: u32,
        crop_top: u32,
    },
    /// A rectangle of a board, in pixels of its image; its only child fills it.
    Slot {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
    /// Nothing to show, with the reason.
    Empty {
        message: String,
    },
    /// Its first child is the trigger item; while open, a second child is
    /// a column with the content.
    Popup {
        open: bool,
    },
}

/// A kind of hint a list can hold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct HintKindView {
    pub id: String,
    pub name: String,
}

/// One line of a hint list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct HintRowView {
    pub index: u32,
    /// The kind written, or none while the line is empty.
    pub kind: Option<String>,
    /// The hint in a few words, such as "Frogs 2: Hookshot".
    pub summary: String,
    pub note: String,
    pub done: bool,
    /// The location written in the layout, for Always hints.
    pub fixed_location: Option<String>,
    /// The raw values, one per field of the kind, as ids or texts.
    pub values: Vec<Option<String>>,
    /// What each cell of the line shows, one per field of its kind (the
    /// first kind of the list while the line is empty).
    pub cells: Vec<String>,
    /// Which cells hold free text where the field offers a list.
    pub custom: Vec<bool>,
}

/// What an input does on an item, decided by the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum ActionName {
    Advance,
    Retreat,
    CycleMark,
    CycleMarkBack,
    TogglePopup,
    Nothing,
}

/// The action of each input on one item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ActionsView {
    pub left_click: ActionName,
    pub right_click: ActionName,
    pub middle_click: ActionName,
    pub wheel_up: ActionName,
    pub wheel_down: ActionName,
}

/// An item, as it looks now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ItemView {
    /// The item id, such as `oot/hookshot`, sent back with inputs.
    pub item: String,
    pub name: String,
    pub image: AssetRef,
    pub text: Option<String>,
    pub text_look: TextLook,
    /// Where `text` goes.
    pub text_place: PlaceView,
    /// Every mark of the item, each at its place.
    pub marks: Vec<MarkView>,
    /// An image drawn behind the item while it is obtained.
    pub glow: Option<AssetRef>,
    /// What each input does; the renderer sends it back as is.
    pub actions: ActionsView,
    pub size: u32,
    pub opacity: f32,
    pub grayscale: bool,
}

/// The current value of one mark of an item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct MarkView {
    /// The label, when not empty, such as "FOR" under a medallion.
    pub label: Option<String>,
    /// An image drawn at the item's size, such as a check mark.
    pub image: Option<AssetRef>,
    pub look: TextLook,
    pub place: PlaceView,
}

/// Where a text sticks to the item's box, then how far it moves, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct PlaceView {
    pub anchor: AnchorName,
    /// Positive goes right.
    pub x: i32,
    /// Positive goes down.
    pub y: i32,
}

/// The point of the item's box a text sticks to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "kebab-case")]
pub enum AnchorName {
    Center,
    Up,
    Down,
    Left,
    Right,
    UpLeft,
    UpRight,
    DownLeft,
    DownRight,
}

/// A file of a pack; the host turns it into a URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct AssetRef {
    pub pack: String,
    pub path: String,
    /// The cell to show, for an image of a sprite sheet.
    pub region: Option<Region>,
}

/// A rectangle of an image, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
