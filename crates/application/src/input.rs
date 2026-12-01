//! Raw inputs from the renderer, before they become commands
//! (docs/06-architecture.md §4.3).

/// A mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Left,
    Right,
    Middle,
}

/// A turn of the mouse wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WheelDirection {
    Up,
    Down,
}

/// What the player did on an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemInput {
    Press(Button),
    Wheel(WheelDirection),
}
