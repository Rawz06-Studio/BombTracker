//! `themes/<id>.yaml` (docs/05-format-packs.md §7). Every key is optional: a
//! theme only writes what differs from the standard theme.

use crate::diagnostic::{Diagnostics, Position};
use crate::files::PackFiles;
use crate::game::find_item_image;
use crate::images::{ImageSource, Sheets};
use crate::read::{self, MapReader};
use crate::yaml::{Node, Value};
use std::collections::BTreeMap;
use tracker_domain::asset::{AssetPath, Image};
use tracker_domain::id::{Identifier, PackId};
use tracker_domain::theme::{Color, Font, Rendering, Style, Theme};

/// Reads a theme file.
pub fn read_theme(
    node: &Node,
    pack: &PackId,
    files: &PackFiles,
    diagnostics: &mut Diagnostics,
) -> Option<Theme> {
    let mut theme: Theme = Theme::standard();
    let mut map: MapReader<'_> = MapReader::of(node, &node.position.file, diagnostics)?;
    if let Some(value) = map.optional("background")
        && let Some(color) = color(value, diagnostics)
    {
        theme.background = color;
    }
    if let Some(value) = map.optional("font") {
        read_font(value, pack, files, &mut theme.font, diagnostics);
    }
    if let Some(value) = map.optional("item") {
        read_item_look(value, pack, files, &mut theme, diagnostics);
    }
    if let Some(value) = map.optional("styles") {
        theme.styles = read_styles(value, pack, files, diagnostics);
    }
    map.finish(diagnostics);
    Some(theme)
}

fn read_font(
    node: &Node,
    pack: &PackId,
    files: &PackFiles,
    font: &mut Font,
    diagnostics: &mut Diagnostics,
) {
    let Some(mut map) = MapReader::of(node, "`font`", diagnostics) else {
        return;
    };
    if let Some(value) = map.optional("file")
        && let Some(path) = font_file(value, pack, files, diagnostics)
    {
        font.file = Some(path);
    }
    if let Some(size) = map
        .optional("size")
        .and_then(|value| read::unsigned(value, diagnostics))
    {
        font.size = size;
    }
    if let Some(value) = map.optional("color")
        && let Some(color) = color(value, diagnostics)
    {
        font.color = color;
    }
    map.finish(diagnostics);
}

/// A font file of the pack, by its path.
fn font_file(
    node: &Node,
    pack: &PackId,
    files: &PackFiles,
    diagnostics: &mut Diagnostics,
) -> Option<AssetPath> {
    let path: String = read::text(node, diagnostics)?;
    if files.contains(&path) {
        Some(AssetPath::new(pack.clone(), path))
    } else {
        diagnostics.error(&node.position, format!("the file `{path}` does not exist"));
        None
    }
}

/// `item:` holds the size, the gap, the look of missing items and the fonts
/// of the texts drawn over items.
fn read_item_look(
    node: &Node,
    pack: &PackId,
    files: &PackFiles,
    theme: &mut Theme,
    diagnostics: &mut Diagnostics,
) {
    let Some(mut map) = MapReader::of(node, "`item`", diagnostics) else {
        return;
    };
    if let Some(size) = map
        .optional("size")
        .and_then(|value| read::unsigned(value, diagnostics))
    {
        theme.item_size = size;
    }
    if let Some(gap) = map
        .optional("gap")
        .and_then(|value| read::unsigned(value, diagnostics))
    {
        theme.gap = gap;
    }
    if let Some(value) = map.optional("missing") {
        read_missing(value, theme, diagnostics);
    }
    if let Some(value) = map.optional("max_color")
        && let Some(color) = color(value, diagnostics)
    {
        theme.max_color = color;
    }
    if let Some(value) = map.optional("mark_color")
        && let Some(color) = color(value, diagnostics)
    {
        theme.mark_color = color;
    }
    if let Some(value) = map.optional("rendering")
        && let Some(rendering) = rendering(value, diagnostics)
    {
        theme.rendering = rendering;
    }
    // Read last: they start from the theme font and the mark color.
    if let Some(value) = map.optional("text") {
        let mut text_font: Font = theme.font.clone();
        read_font(value, pack, files, &mut text_font, diagnostics);
        theme.item_text = Some(text_font);
    }
    if let Some(value) = map.optional("mark") {
        let mut mark_font: Font = Font {
            color: theme.mark_color.clone(),
            ..theme.font.clone()
        };
        read_font(value, pack, files, &mut mark_font, diagnostics);
        theme.item_mark = Some(mark_font);
    }
    map.finish(diagnostics);
}

fn read_missing(node: &Node, theme: &mut Theme, diagnostics: &mut Diagnostics) {
    let Some(mut map) = MapReader::of(node, "`missing`", diagnostics) else {
        return;
    };
    if let Some(value) = map.optional("opacity")
        && let Some(opacity) = opacity(value, diagnostics)
    {
        theme.missing_opacity = opacity;
    }
    if let Some(value) = map.optional("grayscale") {
        match value.value {
            Value::Boolean(grayscale) => theme.missing_grayscale = grayscale,
            Value::Null
            | Value::Integer(_)
            | Value::Float(_)
            | Value::Text(_)
            | Value::List(_)
            | Value::Map(_) => {
                diagnostics.error(&value.position, "`grayscale` is true or false".to_string())
            }
        }
    }
    map.finish(diagnostics);
}

fn read_styles(
    node: &Node,
    pack: &PackId,
    files: &PackFiles,
    diagnostics: &mut Diagnostics,
) -> BTreeMap<Identifier, Style> {
    let mut styles: BTreeMap<Identifier, Style> = BTreeMap::new();
    let Value::Map(entries) = &node.value else {
        diagnostics.error(
            &node.position,
            format!(
                "`styles` must be a map of styles, not {}",
                node.value.kind()
            ),
        );
        return styles;
    };
    for (key, value) in entries {
        let Some(name) = read::identifier_from(&key.text, &key.position, diagnostics) else {
            continue;
        };
        let Some(mut map) = MapReader::of(value, &format!("the style `{name}`"), diagnostics)
        else {
            continue;
        };
        let size: Option<u32> = map
            .optional("size")
            .and_then(|size_node| read::unsigned(size_node, diagnostics));
        let style_color: Option<Color> = map
            .optional("color")
            .and_then(|color_node| color(color_node, diagnostics));
        let (font_size, font_file): (Option<u32>, Option<AssetPath>) = map
            .optional("font")
            .map(|font_node| style_font(font_node, pack, files, diagnostics))
            .unwrap_or((None, None));
        let glow: Option<Image> = map
            .optional("glow")
            .and_then(|glow_node| decor_image(glow_node, pack, files, diagnostics));
        map.finish(diagnostics);
        styles.insert(
            name,
            Style {
                size,
                color: style_color,
                font_size,
                font_file,
                glow,
            },
        );
    }
    styles
}

/// `font: { file, size }` of a style.
fn style_font(
    node: &Node,
    pack: &PackId,
    files: &PackFiles,
    diagnostics: &mut Diagnostics,
) -> (Option<u32>, Option<AssetPath>) {
    let Some(mut map) = MapReader::of(node, "`font`", diagnostics) else {
        return (None, None);
    };
    let size: Option<u32> = map
        .optional("size")
        .and_then(|size_node| read::unsigned(size_node, diagnostics));
    let file: Option<AssetPath> = map
        .optional("file")
        .and_then(|file_node| font_file(file_node, pack, files, diagnostics));
    map.finish(diagnostics);
    (size, file)
}

/// An image of the pack's `images/` folder, by its name.
pub(crate) fn decor_image(
    node: &Node,
    pack: &PackId,
    files: &PackFiles,
    diagnostics: &mut Diagnostics,
) -> Option<Image> {
    let name: String = read::text(node, diagnostics)?;
    let sheets: Sheets = Sheets::new();
    let source: ImageSource<'_> = ImageSource {
        pack,
        game: None,
        files,
        sheets: &sheets,
    };
    find_item_image(&name, &node.position, &source, diagnostics)
}

fn color(node: &Node, diagnostics: &mut Diagnostics) -> Option<Color> {
    let written: String = read::text(node, diagnostics)?;
    match Color::parse(&written) {
        Ok(color) => Some(color),
        Err(error) => {
            diagnostics.error(&node.position, error.to_string());
            None
        }
    }
}

fn rendering(node: &Node, diagnostics: &mut Diagnostics) -> Option<Rendering> {
    let written: String = read::text(node, diagnostics)?;
    match written.as_str() {
        "smooth" => Some(Rendering::Smooth),
        "pixelated" => Some(Rendering::Pixelated),
        other => {
            report(
                &node.position,
                format!("unknown rendering `{other}`: expected smooth or pixelated"),
                diagnostics,
            );
            None
        }
    }
}

/// A number from 0 to 1.
fn opacity(node: &Node, diagnostics: &mut Diagnostics) -> Option<f32> {
    let value: Option<f64> = match node.value {
        Value::Float(number) => Some(number),
        Value::Integer(number) => i32::try_from(number).ok().map(f64::from),
        Value::Null | Value::Boolean(_) | Value::Text(_) | Value::List(_) | Value::Map(_) => None,
    };
    match value {
        Some(number) if (0.0..=1.0).contains(&number) => {
            #[allow(
                clippy::cast_possible_truncation,
                reason = "an opacity between 0 and 1 fits in an f32"
            )]
            let opacity: f32 = number as f32;
            Some(opacity)
        }
        Some(_) | None => {
            report(
                &node.position,
                "an opacity is a number from 0 to 1, such as 0.5".to_string(),
                diagnostics,
            );
            None
        }
    }
}

fn report(position: &Position, message: String, diagnostics: &mut Diagnostics) {
    diagnostics.error(position, message);
}
