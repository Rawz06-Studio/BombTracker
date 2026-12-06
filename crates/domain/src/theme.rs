//! Themes: the look of a layout, defined once and shared (docs/05-format-packs.md §7).

use crate::asset::{AssetPath, Image};
use crate::id::Identifier;
use std::collections::BTreeMap;
use std::fmt;

/// A color written `#RRGGBB` or `#RRGGBBAA`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Color(String);

/// Why a text is not a color.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ColorError {
    pub written: String,
}

impl fmt::Display for ColorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "`{}` is not a color: write it like \"#1C2E31\"",
            self.written
        )
    }
}

impl Color {
    pub fn parse(written: &str) -> Result<Color, ColorError> {
        let digits: Option<&str> = written.strip_prefix('#');
        let is_valid: bool = digits.is_some_and(|hex| {
            (hex.len() == 6 || hex.len() == 8)
                && hex.chars().all(|character| character.is_ascii_hexdigit())
        });
        if !is_valid {
            return Err(ColorError {
                written: written.to_string(),
            });
        }
        Ok(Color(written.to_uppercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A color known to be valid, for the built-in theme.
    fn from_constant(hex: &str) -> Color {
        Color(hex.to_string())
    }
}

/// How images are scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rendering {
    /// Smoothed, for drawn images.
    Smooth,
    /// Sharp pixels, for pixel art.
    Pixelated,
}

/// A font: a file of the pack, or the system font when `file` is absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Font {
    pub file: Option<AssetPath>,
    pub size: u32,
    pub color: Color,
}

/// A named set of properties a node can use with `style:`, overriding the
/// theme for that node only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Style {
    /// The size of an item, in logical units.
    pub size: Option<u32>,
    /// The color of a text.
    pub color: Option<Color>,
    /// The font size of a text.
    pub font_size: Option<u32>,
    /// The font file of a text.
    pub font_file: Option<AssetPath>,
    /// An image drawn behind an item while it is obtained, such as the
    /// light behind Go Mode.
    pub glow: Option<Image>,
}

/// Sizes, colors and fonts of a layout.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub background: Color,
    pub font: Font,
    /// The font of an item's counter and step text; `font` if absent.
    pub item_text: Option<Font>,
    /// The font of an item's mark label; `font` and `mark_color` if absent.
    pub item_mark: Option<Font>,
    /// Width and height of an item, in logical units.
    pub item_size: u32,
    /// Space between children, in logical units.
    pub gap: u32,
    /// Opacity of an item that is not obtained, from 0 to 1.
    pub missing_opacity: f32,
    pub missing_grayscale: bool,
    /// The text color of a counter or steps at their maximum.
    pub max_color: Color,
    /// The color of mark labels, such as the dungeon of a medallion.
    pub mark_color: Color,
    pub rendering: Rendering,
    pub styles: BTreeMap<Identifier, Style>,
}

impl Theme {
    /// The theme of layouts that do not choose one.
    pub fn standard() -> Theme {
        Theme {
            background: Color::from_constant("#1C2E31"),
            font: Font {
                file: None,
                size: 11,
                color: Color::from_constant("#FFFFFF"),
            },
            item_text: None,
            item_mark: None,
            item_size: 32,
            gap: 4,
            missing_opacity: 0.5,
            missing_grayscale: true,
            max_color: Color::from_constant("#00FF00"),
            mark_color: Color::from_constant("#FFFFFF"),
            rendering: Rendering::Smooth,
            styles: BTreeMap::new(),
        }
    }

    pub fn style(&self, name: &Identifier) -> Option<&Style> {
        self.styles.get(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_written_in_hexadecimal() {
        assert_eq!(Color::parse("#1c2e31").unwrap().as_str(), "#1C2E31");
        assert!(Color::parse("#1C2E31CC").is_ok());
    }

    #[test]
    fn other_color_notations_are_refused() {
        assert!(Color::parse("red").is_err());
        assert!(Color::parse("1C2E31").is_err());
        assert!(Color::parse("#12345").is_err());
    }
}
