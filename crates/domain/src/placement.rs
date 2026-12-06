//! Where the text and the marks of an item are drawn (docs/05-format-packs.md §4.3).

/// The point of the item's box a text sticks to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Anchor {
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

impl Anchor {
    /// The anchor written `name` in a pack, such as `up-right`.
    pub fn parse(name: &str) -> Option<Anchor> {
        match name {
            "center" => Some(Anchor::Center),
            "up" => Some(Anchor::Up),
            "down" => Some(Anchor::Down),
            "left" => Some(Anchor::Left),
            "right" => Some(Anchor::Right),
            "up-left" => Some(Anchor::UpLeft),
            "up-right" => Some(Anchor::UpRight),
            "down-left" => Some(Anchor::DownLeft),
            "down-right" => Some(Anchor::DownRight),
            _other => None,
        }
    }
}

/// Every anchor name, for error messages and suggestions.
pub const ANCHOR_NAMES: [&str; 9] = [
    "center",
    "up",
    "down",
    "left",
    "right",
    "up-left",
    "up-right",
    "down-left",
    "down-right",
];

/// A move from the anchor, in pixels: positive `x` goes right, positive `y`
/// goes down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shift {
    pub x: i32,
    pub y: i32,
}

impl Shift {
    pub fn none() -> Shift {
        Shift { x: 0, y: 0 }
    }

    /// Both moves, one after the other.
    pub fn plus(self, other: Shift) -> Shift {
        Shift {
            x: self.x.saturating_add(other.x),
            y: self.y.saturating_add(other.y),
        }
    }
}

/// Where a text or a mark goes, and its font size if not the theme's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    pub anchor: Anchor,
    pub shift: Shift,
    pub font_size: Option<u32>,
}

impl Placement {
    /// At `anchor`, not moved, in the theme's font size.
    pub fn at(anchor: Anchor) -> Placement {
        Placement {
            anchor,
            shift: Shift::none(),
            font_size: None,
        }
    }

    /// Where an item's step or counter text goes when the pack does not say.
    pub fn standard_text() -> Placement {
        Placement::at(Anchor::DownRight)
    }

    /// Where a mark goes when the pack does not say: under the item.
    pub fn standard_mark() -> Placement {
        Placement::at(Anchor::Down)
    }

    /// This placement, fine-tuned by a slot: the shifts add up, the slot's
    /// font size wins.
    pub fn adjusted(self, adjustment: &Adjustment) -> Placement {
        Placement {
            anchor: self.anchor,
            shift: self.shift.plus(adjustment.shift),
            font_size: adjustment.font_size.or(self.font_size),
        }
    }
}

/// A relative change a slot of a background makes to a placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adjustment {
    pub shift: Shift,
    pub font_size: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slot_adds_its_shift_and_keeps_the_anchor() {
        let placement = Placement {
            anchor: Anchor::Down,
            shift: Shift { x: 0, y: 12 },
            font_size: Some(13),
        };

        let adjusted = placement.adjusted(&Adjustment {
            shift: Shift { x: 2, y: -3 },
            font_size: None,
        });

        assert_eq!(adjusted.anchor, Anchor::Down);
        assert_eq!(adjusted.shift, Shift { x: 2, y: 9 });
        assert_eq!(adjusted.font_size, Some(13));
    }

    #[test]
    fn anchors_are_read_by_name() {
        for name in ANCHOR_NAMES {
            assert!(Anchor::parse(name).is_some());
        }
        assert_eq!(Anchor::parse("top"), None);
    }
}
