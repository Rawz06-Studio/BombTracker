//! `presets/<id>.yaml`: a ready-made composition (docs/05-format-packs.md §8).
//!
//! ```yaml
//! name: Keysanity
//! arrangement:
//!   row:
//!     - compact: 70%
//!     - column: [keys, hints]
//! ```

use crate::diagnostic::{Diagnostics, Position};
use crate::read::{self, MapReader};
use crate::suggest::with_suggestion;
use crate::yaml::{Node, Value};
use std::collections::BTreeSet;
use tracker_domain::composition::{Arrangement, Composition, Direction, Part, Preset, Split};
use tracker_domain::id::{Identifier, LayoutId, PackId};

/// What reading a preset needs to know: its pack and that pack's layouts.
pub struct PresetContext<'a> {
    pub pack: &'a PackId,
    pub layouts: &'a BTreeSet<Identifier>,
}

/// Reads a preset file.
pub fn read_preset(
    id: LayoutId,
    node: &Node,
    context: &PresetContext<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Preset> {
    let mut map: MapReader<'_> = MapReader::of(node, &node.position.file, diagnostics)?;
    let name: Option<String> = map
        .required("name", diagnostics)
        .and_then(|value| read::text(value, diagnostics));
    let layouts_node: Option<&Node> = map.optional("layouts");
    let arrangement_node: Option<&Node> = map.optional("arrangement");
    map.finish(diagnostics);

    let arrangement: Arrangement = match (arrangement_node, layouts_node) {
        (Some(arrangement), _) => read_arrangement(arrangement, context, diagnostics)?,
        // Without an arrangement, the layouts go side by side.
        (None, Some(layouts)) => {
            let panes: Vec<Arrangement> = read::list(layouts, diagnostics)?
                .iter()
                .filter_map(|entry| layout_reference(entry, context, diagnostics))
                .map(Arrangement::Pane)
                .collect();
            row_of(panes, &node.position, diagnostics)?
        }
        (None, None) => {
            diagnostics.error(
                &node.position,
                "a preset needs an `arrangement` or a list of `layouts`".to_string(),
            );
            return None;
        }
    };
    Some(Preset {
        id,
        name: name?,
        composition: Composition::arranged(arrangement),
    })
}

fn row_of(
    mut panes: Vec<Arrangement>,
    position: &Position,
    diagnostics: &mut Diagnostics,
) -> Option<Arrangement> {
    match panes.len() {
        0 => {
            diagnostics.error(position, "a preset needs at least one layout".to_string());
            None
        }
        1 => panes.pop(),
        _ => Some(Arrangement::Split(Split {
            direction: Direction::Row,
            parts: panes
                .into_iter()
                .map(|arrangement| Part {
                    share: 100,
                    arrangement,
                })
                .collect(),
        })),
    }
}

/// A layout name, `row: [...]` or `column: [...]`.
fn read_arrangement(
    node: &Node,
    context: &PresetContext<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Arrangement> {
    match &node.value {
        Value::Text(_) => layout_reference(node, context, diagnostics).map(Arrangement::Pane),
        Value::Map(entries) => {
            let [(key, value)] = entries.as_slice() else {
                diagnostics.error(
                    &node.position,
                    "write a single `row:` or `column:` here".to_string(),
                );
                return None;
            };
            let direction: Direction = match key.text.as_str() {
                "row" => Direction::Row,
                "column" => Direction::Column,
                other => {
                    diagnostics.error(
                        &key.position,
                        with_suggestion(
                            format!("unknown arrangement `{other}`: expected row or column"),
                            other,
                            ["row", "column"],
                        ),
                    );
                    return None;
                }
            };
            read_split(direction, value, context, diagnostics)
        }
        Value::Null | Value::Boolean(_) | Value::Integer(_) | Value::Float(_) | Value::List(_) => {
            diagnostics.error(
                &node.position,
                "expected a layout name, `row:` or `column:`".to_string(),
            );
            None
        }
    }
}

/// The parts of a split: `compact`, `compact: 70%` or a nested split. Parts
/// without a share split what the others leave equally.
fn read_split(
    direction: Direction,
    node: &Node,
    context: &PresetContext<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Arrangement> {
    let entries: &[Node] = read::list(node, diagnostics)?;
    let mut parts: Vec<(Option<u32>, Arrangement)> = Vec::new();
    for entry in entries {
        let part: Option<(Option<u32>, Arrangement)> = match &entry.value {
            // `- compact: 70%`: a layout and its share.
            Value::Map(pairs)
                if pairs.len() == 1
                    && pairs
                        .first()
                        .is_some_and(|(key, _)| key.text != "row" && key.text != "column") =>
            {
                pairs.first().and_then(|(key, share_node)| {
                    let share: u32 = percentage(share_node, diagnostics)?;
                    let layout: LayoutId =
                        layout_name(&key.text, &key.position, context, diagnostics)?;
                    Some((Some(share), Arrangement::Pane(layout)))
                })
            }
            Value::Null
            | Value::Boolean(_)
            | Value::Integer(_)
            | Value::Float(_)
            | Value::Text(_)
            | Value::List(_)
            | Value::Map(_) => {
                read_arrangement(entry, context, diagnostics).map(|arrangement| (None, arrangement))
            }
        };
        parts.extend(part);
    }
    let given: u32 = parts.iter().filter_map(|(share, _)| *share).sum();
    let without_share: u32 =
        u32::try_from(parts.iter().filter(|(share, _)| share.is_none()).count()).unwrap_or(1);
    let remaining: u32 = (100u32.saturating_sub(given) / without_share.max(1)).max(1);
    let parts: Vec<Part> = parts
        .into_iter()
        .map(|(share, arrangement)| Part {
            share: share.unwrap_or(remaining),
            arrangement,
        })
        .collect();
    if parts.len() < 2 {
        diagnostics.error(
            &node.position,
            "a row or a column needs at least two parts".to_string(),
        );
        return None;
    }
    Some(Arrangement::Split(Split { direction, parts }))
}

/// `70%` or `70`.
fn percentage(node: &Node, diagnostics: &mut Diagnostics) -> Option<u32> {
    let written: String = read::text(node, diagnostics)?;
    let parsed: Option<u32> = written
        .trim_end_matches('%')
        .trim()
        .parse()
        .ok()
        .filter(|share| (1..=100).contains(share));
    if parsed.is_none() {
        diagnostics.error(
            &node.position,
            format!("`{written}` is not a share: write it like 70%"),
        );
    }
    parsed
}

fn layout_reference(
    node: &Node,
    context: &PresetContext<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<LayoutId> {
    let written: String = read::text(node, diagnostics)?;
    layout_name(&written, &node.position, context, diagnostics)
}

/// `compact` (this pack) or `oot-keys/keys` (another pack).
fn layout_name(
    written: &str,
    position: &Position,
    context: &PresetContext<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<LayoutId> {
    match written.split_once('/') {
        Some((pack, name)) => Some(LayoutId::new(
            PackId::new(read::identifier_from(pack, position, diagnostics)?),
            read::identifier_from(name, position, diagnostics)?,
        )),
        None => {
            let name: Identifier = read::identifier_from(written, position, diagnostics)?;
            if !context.layouts.contains(&name) {
                diagnostics.error(
                    position,
                    with_suggestion(
                        format!(
                            "unknown layout `{written}`: list it under `layouts:` in pack.yaml"
                        ),
                        written,
                        context.layouts.iter().map(Identifier::as_str),
                    ),
                );
                return None;
            }
            Some(LayoutId::new(context.pack.clone(), name))
        }
    }
}
