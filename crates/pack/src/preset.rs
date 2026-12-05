//! `presets/<id>.yaml`: a ready-made composition (docs/05-format-packs.md §8).
//!
//! ```yaml
//! name: Keysanity
//! arrangement:
//!   row:
//!     - compact
//!     - column: [keys, hints]
//! ```

use crate::diagnostic::{Diagnostics, Position};
use crate::read::{self, MapReader};
use crate::suggest::with_suggestion;
use crate::yaml::{Node, Value};
use std::collections::BTreeSet;
use tracker_domain::composition::{Arrangement, Composition, Direction, Preset, Split};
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
            parts: panes,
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

/// The parts of a split: `compact` or a nested split. Layouts keep their
/// size (docs/05-format-packs.md §6.5), so a part has no share: `compact: 70%`
/// is an error that says so.
fn read_split(
    direction: Direction,
    node: &Node,
    context: &PresetContext<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Arrangement> {
    let entries: &[Node] = read::list(node, diagnostics)?;
    let mut parts: Vec<Arrangement> = Vec::new();
    for entry in entries {
        let part: Option<Arrangement> = match &entry.value {
            // `- compact: 70%`: the share of the old format.
            Value::Map(pairs)
                if pairs.len() == 1
                    && pairs
                        .first()
                        .is_some_and(|(key, _)| key.text != "row" && key.text != "column") =>
            {
                if let Some((key, _)) = pairs.first() {
                    diagnostics.error(
                        &entry.position,
                        format!(
                            "layouts keep their size, so a part has no share: write `- {}` without a percentage",
                            key.text
                        ),
                    );
                }
                None
            }
            Value::Null
            | Value::Boolean(_)
            | Value::Integer(_)
            | Value::Float(_)
            | Value::Text(_)
            | Value::List(_)
            | Value::Map(_) => read_arrangement(entry, context, diagnostics),
        };
        parts.extend(part);
    }
    if parts.len() < 2 {
        diagnostics.error(
            &node.position,
            "a row or a column needs at least two parts".to_string(),
        );
        return None;
    }
    Some(Arrangement::Split(Split { direction, parts }))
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
