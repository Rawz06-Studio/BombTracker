//! `backgrounds/<id>.yaml`: an image and its named slots
//! (docs/05-format-packs.md §6.6). The pixels describe the image; layouts
//! only name the slots.

use crate::diagnostic::{Diagnostics, Position};
use crate::files::PackFiles;
use crate::game::find_item_image;
use crate::images::{ImageSource, Sheets, cell_size};
use crate::placement::read_adjustment;
use crate::read::{self, MapReader};
use crate::yaml::{Node, Value};
use tracker_domain::id::{Identifier, PackId};
use tracker_domain::layout::{Background, Crop, SlotAdjustments, SlotArea};
use tracker_domain::placement::Adjustment;

/// A background read from its file, with the place of each slot in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackgroundFile {
    pub background: Background,
    /// In the order of the file, with where each one is written.
    pub slots: Vec<NamedSlot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedSlot {
    pub name: Identifier,
    pub area: SlotArea,
    /// How the slot fine-tunes the texts of its item (docs/05 §6.6).
    pub adjustments: SlotAdjustments,
    pub position: Position,
}

impl BackgroundFile {
    pub fn slot(&self, name: &Identifier) -> Option<&NamedSlot> {
        self.slots.iter().find(|slot| &slot.name == name)
    }
}

/// Reads a background file; its image is found by name in the pack's
/// `images/` folder.
pub fn read_background(
    node: &Node,
    pack: &PackId,
    files: &PackFiles,
    diagnostics: &mut Diagnostics,
) -> Option<BackgroundFile> {
    let mut map: MapReader<'_> = MapReader::of(node, &node.position.file, diagnostics)?;
    let image_node: Option<&Node> = map.required("image", diagnostics);
    let size: Option<(u32, u32)> = map
        .required("size", diagnostics)
        .and_then(|size_node| cell_size(size_node, diagnostics));
    let crop_node: Option<&Node> = map.optional("crop");
    let slots_node: Option<&Node> = map.required("slots", diagnostics);
    map.finish(diagnostics);

    let sheets: Sheets = Sheets::new();
    let source: ImageSource<'_> = ImageSource {
        pack,
        game: None,
        files,
        sheets: &sheets,
    };
    let image = image_node.and_then(|value| {
        let name: String = read::text(value, diagnostics)?;
        find_item_image(&name, &value.position, &source, diagnostics)
    });
    let (width, height): (u32, u32) = size?;
    let crop: Crop = match crop_node {
        Some(crop_value) => read_crop(crop_value, width, height, diagnostics)?,
        None => Crop::NONE,
    };
    let visible: SlotArea = SlotArea {
        x: crop.left,
        y: crop.top,
        width: width.saturating_sub(crop.left + crop.right),
        height: height.saturating_sub(crop.top + crop.bottom),
    };
    let slots: Vec<NamedSlot> = read_slots(slots_node?, width, height, visible, diagnostics);
    Some(BackgroundFile {
        background: Background {
            image: image?,
            width,
            height,
            crop,
        },
        slots,
    })
}

/// `crop: { top: 12 }`: pixels taken off the edges of the image, 0 where
/// not written. What is left must not be empty.
fn read_crop(node: &Node, width: u32, height: u32, diagnostics: &mut Diagnostics) -> Option<Crop> {
    let mut map: MapReader<'_> = MapReader::of(node, "`crop`", diagnostics)?;
    let mut edge = |name: &str| -> u32 {
        map.optional(name)
            .and_then(|value| read::unsigned(value, diagnostics))
            .unwrap_or(0)
    };
    let crop: Crop = Crop {
        top: edge("top"),
        right: edge("right"),
        bottom: edge("bottom"),
        left: edge("left"),
    };
    map.finish(diagnostics);
    let too_wide: bool = crop.left.saturating_add(crop.right) >= width;
    let too_high: bool = crop.top.saturating_add(crop.bottom) >= height;
    if too_wide || too_high {
        diagnostics.error(
            &node.position,
            format!("the crop leaves nothing of the image, which is {width}x{height}"),
        );
        return None;
    }
    Some(crop)
}

fn read_slots(
    node: &Node,
    width: u32,
    height: u32,
    visible: SlotArea,
    diagnostics: &mut Diagnostics,
) -> Vec<NamedSlot> {
    let Value::Map(entries) = &node.value else {
        diagnostics.error(
            &node.position,
            format!("`slots` must be a map of slots, not {}", node.value.kind()),
        );
        return Vec::new();
    };
    let mut slots: Vec<NamedSlot> = Vec::new();
    for (key, value) in entries {
        let Some(name) = read::identifier_from(&key.text, &key.position, diagnostics) else {
            continue;
        };
        if slots.iter().any(|slot| slot.name == name) {
            diagnostics.error(&key.position, format!("the slot `{name}` is defined twice"));
            continue;
        }
        let Some((area, adjustments)) = read_slot(value, diagnostics) else {
            continue;
        };
        let inside: bool = area.x.saturating_add(area.width) <= width
            && area.y.saturating_add(area.height) <= height;
        if !inside {
            diagnostics.error(
                &value.position,
                format!("the slot `{name}` goes out of the image, which is {width}x{height}"),
            );
            continue;
        }
        // Slots keep the coordinates of the whole image; a crop must not cut them.
        let shown: bool = area.x >= visible.x
            && area.y >= visible.y
            && area.x + area.width <= visible.x + visible.width
            && area.y + area.height <= visible.y + visible.height;
        if !shown {
            diagnostics.error(
                &value.position,
                format!("the slot `{name}` is cut by the crop of the image"),
            );
            continue;
        }
        slots.push(NamedSlot {
            name,
            area,
            adjustments,
            position: key.position.clone(),
        });
    }
    slots
}

/// `{ x, y, size }` for a square, `{ x, y, width, height }` for a rectangle,
/// with `text:` and `marks:` to fine-tune the item's texts.
fn read_slot(node: &Node, diagnostics: &mut Diagnostics) -> Option<(SlotArea, SlotAdjustments)> {
    let mut map: MapReader<'_> = MapReader::of(node, "a slot", diagnostics)?;
    let x: Option<u32> = map
        .required("x", diagnostics)
        .and_then(|value| read::unsigned(value, diagnostics));
    let y: Option<u32> = map
        .required("y", diagnostics)
        .and_then(|value| read::unsigned(value, diagnostics));
    let size: Option<u32> = map
        .optional("size")
        .and_then(|value| read::unsigned(value, diagnostics));
    let width: Option<u32> = map
        .optional("width")
        .and_then(|value| read::unsigned(value, diagnostics));
    let height: Option<u32> = map
        .optional("height")
        .and_then(|value| read::unsigned(value, diagnostics));
    let text: Option<Adjustment> = map
        .optional("text")
        .and_then(|value| read_adjustment(value, diagnostics));
    let marks: Vec<(Identifier, Adjustment)> = map
        .optional("marks")
        .map(|value| read_mark_adjustments(value, diagnostics))
        .unwrap_or_default();
    map.finish(diagnostics);
    let (width, height): (u32, u32) = match (size, width, height) {
        (Some(side), None, None) => (side, side),
        (None, Some(width), Some(height)) => (width, height),
        (Some(_), _, _) | (None, _, _) => {
            diagnostics.error(
                &node.position,
                "a slot has `size` (a square), or `width` and `height` (a rectangle)".to_string(),
            );
            return None;
        }
    };
    if width == 0 || height == 0 {
        diagnostics.error(&node.position, "a slot cannot be empty".to_string());
        return None;
    }
    let area: SlotArea = SlotArea {
        x: x?,
        y: y?,
        width,
        height,
    };
    Some((area, SlotAdjustments { text, marks }))
}

/// `marks: { dungeon: { shift: { down: 1 } } }`, by mark name.
fn read_mark_adjustments(
    node: &Node,
    diagnostics: &mut Diagnostics,
) -> Vec<(Identifier, Adjustment)> {
    let Value::Map(entries) = &node.value else {
        diagnostics.error(
            &node.position,
            format!("`marks` must be a map of marks, not {}", node.value.kind()),
        );
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|(key, value)| {
            let name: Identifier = read::identifier_from(&key.text, &key.position, diagnostics)?;
            let adjustment: Adjustment = read_adjustment(value, diagnostics)?;
            Some((name, adjustment))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::yaml::parse;

    fn pack() -> PackId {
        PackId::new(Identifier::parse("oot-test").unwrap())
    }

    fn files() -> PackFiles {
        let mut files = PackFiles::new();
        files.add_path("images/board.png".to_string());
        files
    }

    fn read(text: &str) -> (Option<BackgroundFile>, Vec<String>) {
        let node = parse("backgrounds/board.yaml", text).unwrap();
        let mut diagnostics = Diagnostics::new();
        let file = read_background(&node, &pack(), &files(), &mut diagnostics);
        let messages = diagnostics
            .into_vec()
            .into_iter()
            .map(|diagnostic| diagnostic.message)
            .collect();
        (file, messages)
    }

    #[test]
    fn squares_and_rectangles_are_read() {
        let (file, messages) = read(
            "image: board\nsize: 100x50\nslots:\n  bow: { x: 10, y: 5, size: 30, text: { shift: { up: 3 } } }\n  notes: { x: 50, y: 0, width: 50, height: 50 }\n",
        );

        assert_eq!(messages, Vec::<String>::new());
        let file = file.unwrap();
        assert_eq!(file.background.width, 100);
        let notes = file.slot(&Identifier::parse("notes").unwrap()).unwrap();
        assert_eq!(notes.area.width, 50);
        assert_eq!(
            file.slots[0].adjustments.text.map(|text| text.shift.y),
            Some(-3)
        );
        assert_eq!(file.slots[0].area.height, 30);
    }

    #[test]
    fn a_slot_out_of_the_image_is_refused() {
        let (_, messages) =
            read("image: board\nsize: 100x50\nslots:\n  bow: { x: 80, y: 5, size: 30 }\n");

        assert_eq!(
            messages,
            vec!["the slot `bow` goes out of the image, which is 100x50"]
        );
    }

    #[test]
    fn a_slot_needs_a_size() {
        let (_, messages) = read("image: board\nsize: 100x50\nslots:\n  bow: { x: 1, y: 5 }\n");

        assert_eq!(
            messages,
            vec!["a slot has `size` (a square), or `width` and `height` (a rectangle)"]
        );
    }

    #[test]
    fn a_crop_takes_edges_off_and_keeps_the_slots_where_they_are() {
        let (file, messages) = read(
            "image: board\nsize: 100x50\ncrop: { top: 10, left: 5 }\nslots:\n  bow: { x: 10, y: 15, size: 30 }\n",
        );

        assert_eq!(messages, Vec::<String>::new());
        let background = file.unwrap().background;
        assert_eq!(background.visible_width(), 95);
        assert_eq!(background.visible_height(), 40);
    }

    #[test]
    fn a_slot_cut_by_the_crop_is_an_error() {
        let (_, messages) = read(
            "image: board\nsize: 100x50\ncrop: { top: 10 }\nslots:\n  bow: { x: 10, y: 5, size: 30 }\n",
        );

        assert_eq!(
            messages,
            vec!["the slot `bow` is cut by the crop of the image"]
        );
    }

    #[test]
    fn a_crop_cannot_take_the_whole_image() {
        let (file, messages) =
            read("image: board\nsize: 100x50\ncrop: { top: 30, bottom: 20 }\nslots: {}\n");

        assert!(file.is_none());
        assert_eq!(
            messages,
            vec!["the crop leaves nothing of the image, which is 100x50"]
        );
    }
}
