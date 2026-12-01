//! The view tree sent to the renderer. Its TypeScript types are generated
//! from these structures (docs/06-architecture.md §4.1).

use serde::{Deserialize, Serialize};
use tsify::Tsify;

/// What the renderer draws.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ViewTree {
    pub root: ViewNode,
    pub background: String,
    /// Sharp pixels for every image, for pixel art.
    pub pixelated: bool,
    /// Scale the whole layout to fill the window (`resize: scale`); otherwise
    /// it keeps its size and automatic grids fill the width.
    pub scale_to_window: bool,
    /// The pack fonts the tree uses, to load before drawing.
    pub fonts: Vec<FontFace>,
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
    },
    Column {
        gap: u32,
    },
    /// `columns` absent: as many columns of `item_size` as the width allows.
    Grid {
        columns: Option<u32>,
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
        look: TextLook,
    },
    /// Its first child is the trigger item; while open, a second child is
    /// a column with the content.
    Popup {
        open: bool,
    },
}

/// What an input does on an item, decided by the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum ActionName {
    Advance,
    Retreat,
    CycleMark,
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
    /// The label of the item's first mark, unless it is on its first value
    /// ("nothing yet"), such as "FOR" under a medallion.
    pub mark: Option<String>,
    pub mark_look: TextLook,
    /// What each input does; the renderer sends it back as is.
    pub actions: ActionsView,
    pub size: u32,
    pub opacity: f32,
    pub grayscale: bool,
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
