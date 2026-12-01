//! Data exchanged with the TypeScript side. Plain structures only: the rules
//! live in the other crates.

use serde::{Deserialize, Serialize};
use tracker_view::tree::{ActionName, ViewTree};
use tsify::Tsify;

/// The files of a pack, as the host read them.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct PackFilesInput {
    /// Every file of the pack, relative to its folder.
    pub paths: Vec<String>,
    /// The content of its YAML files.
    pub texts: Vec<TextFile>,
}

/// One text file of a pack.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct TextFile {
    pub path: String,
    pub content: String,
}

/// What loading a pack gave.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct LoadResult {
    /// True when the pack loaded without error.
    pub ok: bool,
    pub pack_name: Option<String>,
    pub diagnostics: Vec<DiagnosticView>,
}

/// One error or warning, ready to display.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticView {
    pub severity: DiagnosticSeverity,
    pub message: String,
    /// `file:line:column`, or a file.
    pub location: String,
    /// The message, the location and the line it points to, ready to print.
    pub full_text: String,
}

/// Whether the pack can load despite the problem.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum DiagnosticSeverity {
    Error,
    Warning,
}

/// The current view, absent while no pack is open.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ViewResult {
    pub tree: Option<ViewTree>,
}

/// A side of a zone, where a layout is dropped.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum EdgeName {
    Left,
    Right,
    Top,
    Bottom,
}

/// A raw input from the renderer (docs/06-architecture.md §4.3).
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum InputEvent {
    /// An input on an item, with the action the view gave for that input.
    Item {
        item: String,
        action: ActionName,
    },
    /// The new text of a note.
    Note {
        note: String,
        text: String,
    },
    ClosePopup,
    Reset,
    Undo,
    Redo,
    StartArranging,
    StopArranging,
    /// Puts a layout on screen, or shows it again.
    ShowLayout {
        layout: String,
    },
    HideLayout {
        layout: String,
    },
    RemoveLayout {
        layout: String,
    },
    MoveLayout {
        layout: String,
        target: String,
        edge: EdgeName,
    },
    /// New shares for the parts of the split at `path` ("0.1"; "" for the root).
    Resize {
        path: String,
        shares: Vec<u32>,
    },
    UsePreset {
        preset: String,
    },
}

/// A key pressed with its modifiers; `command` is Ctrl, or Cmd on macOS.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct KeyInput {
    pub key: String,
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
}

/// What a shortcut asks the host to do.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutName {
    Undo,
    Redo,
    ToggleArranging,
    Reset,
    Escape,
}

/// The shortcut of a key, if any.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutResult {
    pub shortcut: Option<ShortcutName>,
}

/// A saved session: what is on screen and the state of every item.
/// `version` lets a later tracker read older saves (docs/06-architecture.md §7).
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct SessionSave {
    pub version: u32,
    pub arrangement: Option<ArrangementSave>,
    pub hidden: Vec<String>,
    pub items: Vec<ItemSave>,
    pub notes: Vec<NoteSave>,
}

/// The zones of the window, as saved.
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ArrangementSave {
    Pane { layout: String },
    Split { row: bool, parts: Vec<PartSave> },
}

#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct PartSave {
    pub share: u32,
    pub arrangement: ArrangementSave,
}

#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct ItemSave {
    pub item: String,
    pub progress: u32,
    pub marks: Vec<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub struct NoteSave {
    pub note: String,
    pub text: String,
}
