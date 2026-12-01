//! Data exchanged with the TypeScript side. Plain structures only: the rules
//! live in the other crates.

use serde::{Deserialize, Serialize};
use tracker_view::tree::ViewTree;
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
    /// True when a layout is now open.
    pub ok: bool,
    pub pack_name: Option<String>,
    pub layout_name: Option<String>,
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

/// A raw input from the renderer (docs/06-architecture.md §4.3).
#[derive(Debug, Clone, Serialize, Deserialize, Tsify)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum InputEvent {
    Pointer { item: String, button: PointerButton },
    Wheel { item: String, direction: WheelTurn },
    Reset,
}

/// A mouse button.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum PointerButton {
    Left,
    Right,
    Middle,
}

/// A turn of the mouse wheel.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Tsify)]
#[serde(rename_all = "camelCase")]
pub enum WheelTurn {
    Up,
    Down,
}
