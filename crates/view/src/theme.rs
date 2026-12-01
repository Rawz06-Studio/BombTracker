//! The look of items and texts. Themes are read from packs with ticket 2.3;
//! until then every layout uses the standard theme.

/// Sizes and colors used to build the view.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub background: String,
    pub text_color: String,
    /// The text color of a counter or steps at their maximum.
    pub max_color: String,
    /// The color of mark labels, such as the dungeon of a medallion.
    pub mark_color: String,
    /// Width and height of an item, in logical units.
    pub item_size: u32,
    /// Space between children, in logical units.
    pub gap: u32,
    pub missing_opacity: f32,
    pub missing_grayscale: bool,
}

impl Theme {
    /// The default theme (docs/05-format-packs.md §7).
    pub fn standard() -> Theme {
        Theme {
            background: "#1C2E31".to_string(),
            text_color: "#FFFFFF".to_string(),
            max_color: "#00FF00".to_string(),
            mark_color: "#FFFFFF".to_string(),
            item_size: 32,
            gap: 4,
            missing_opacity: 0.5,
            missing_grayscale: true,
        }
    }
}
