//! `show:`, `text:` and the slot adjustments: where texts and marks of an
//! item are drawn (docs/05-format-packs.md §4.3).

use crate::diagnostic::Diagnostics;
use crate::read::{self, MapReader};
use crate::suggest::with_suggestion;
use crate::yaml::Node;
use tracker_domain::placement::{ANCHOR_NAMES, Adjustment, Anchor, Placement, Shift};

/// `{ at, shift, font_size }`; `at` is `standard` when absent.
pub fn read_placement(
    node: &Node,
    standard: Placement,
    diagnostics: &mut Diagnostics,
) -> Option<Placement> {
    let mut map: MapReader<'_> = MapReader::of(node, "a placement", diagnostics)?;
    let anchor: Option<Anchor> = match map.optional("at") {
        Some(at) => Some(read_anchor(at, diagnostics)?),
        None => None,
    };
    let shift: Shift = match map.optional("shift") {
        Some(shift_node) => read_shift(shift_node, diagnostics)?,
        None => Shift::none(),
    };
    let font_size: Option<u32> = map
        .optional("font_size")
        .and_then(|size| read::unsigned(size, diagnostics));
    map.finish(diagnostics);
    Some(Placement {
        anchor: anchor.unwrap_or(standard.anchor),
        shift: standard.shift.plus(shift),
        font_size: font_size.or(standard.font_size),
    })
}

/// `{ shift, font_size }` of a slot: relative only, the anchor stays.
pub fn read_adjustment(node: &Node, diagnostics: &mut Diagnostics) -> Option<Adjustment> {
    let mut map: MapReader<'_> = MapReader::of(node, "a slot adjustment", diagnostics)?;
    let shift: Shift = match map.optional("shift") {
        Some(shift_node) => read_shift(shift_node, diagnostics)?,
        None => Shift::none(),
    };
    let font_size: Option<u32> = map
        .optional("font_size")
        .and_then(|size| read::unsigned(size, diagnostics));
    map.finish(diagnostics);
    Some(Adjustment { shift, font_size })
}

fn read_anchor(node: &Node, diagnostics: &mut Diagnostics) -> Option<Anchor> {
    let written: String = read::text(node, diagnostics)?;
    let anchor: Option<Anchor> = Anchor::parse(&written);
    if anchor.is_none() {
        let message: String = with_suggestion(
            format!(
                "unknown anchor `{written}`: expected {}",
                ANCHOR_NAMES.join(", ")
            ),
            &written,
            ANCHOR_NAMES,
        );
        diagnostics.error(&node.position, message);
    }
    anchor
}

/// `{ up: 3, right: 10 }`: pixels in each direction.
fn read_shift(node: &Node, diagnostics: &mut Diagnostics) -> Option<Shift> {
    let mut map: MapReader<'_> = MapReader::of(node, "a shift", diagnostics)?;
    let up: i32 = pixels(map.optional("up"), diagnostics);
    let down: i32 = pixels(map.optional("down"), diagnostics);
    let left: i32 = pixels(map.optional("left"), diagnostics);
    let right: i32 = pixels(map.optional("right"), diagnostics);
    map.finish(diagnostics);
    Some(Shift {
        x: right - left,
        y: down - up,
    })
}

/// A number of pixels in one direction; 0 when absent.
fn pixels(node: Option<&Node>, diagnostics: &mut Diagnostics) -> i32 {
    node.and_then(|value| read::unsigned(value, diagnostics))
        .and_then(|amount| i32::try_from(amount).ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::yaml::parse;

    fn read(text: &str) -> (Option<Placement>, Vec<String>) {
        let node = parse("games/oot/game.yaml", text).unwrap();
        let mut diagnostics = Diagnostics::new();
        let placement = read_placement(&node, Placement::standard_mark(), &mut diagnostics);
        let messages = diagnostics
            .into_vec()
            .into_iter()
            .map(|diagnostic| diagnostic.message)
            .collect();
        (placement, messages)
    }

    #[test]
    fn a_placement_has_an_anchor_a_shift_and_a_size() {
        let (placement, messages) =
            read("{ at: up-right, shift: { right: 10, up: 11 }, font_size: 9 }");

        assert_eq!(messages, Vec::<String>::new());
        let placement = placement.unwrap();
        assert_eq!(placement.anchor, Anchor::UpRight);
        assert_eq!(placement.shift, Shift { x: 10, y: -11 });
        assert_eq!(placement.font_size, Some(9));
    }

    #[test]
    fn an_unknown_anchor_is_reported_with_a_suggestion() {
        let (_, messages) = read("{ at: up-rigth }");

        assert_eq!(
            messages,
            vec![
                "unknown anchor `up-rigth`: expected center, up, down, left, right, up-left, up-right, down-left, down-right: did you mean `up-right`?"
            ]
        );
    }
}
