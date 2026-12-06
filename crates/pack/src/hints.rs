//! The hint part of `game.yaml`: zones, goals, hintable locations and hint
//! kinds (docs/05-format-packs.md §4.1).

use crate::diagnostic::Diagnostics;
use crate::read::{self, MapReader};
use crate::suggest::with_suggestion;
use crate::yaml::{Node, Value};
use tracker_domain::hint::{HintCatalog, HintField, HintKind, Named};
use tracker_domain::id::Identifier;

/// The nodes of `game.yaml` that describe hints.
pub struct HintNodes<'a> {
    pub zones: Option<&'a Node>,
    pub goals: Option<&'a Node>,
    pub locations: Option<&'a Node>,
    pub kinds: Option<&'a Node>,
}

pub fn read_hint_catalog(nodes: &HintNodes<'_>, diagnostics: &mut Diagnostics) -> HintCatalog {
    HintCatalog {
        zones: nodes
            .zones
            .map(|node| read_named(node, "zones", diagnostics))
            .unwrap_or_default(),
        goals: nodes
            .goals
            .map(|node| read_named(node, "goals", diagnostics))
            .unwrap_or_default(),
        locations: nodes
            .locations
            .map(|node| read_named(node, "locations", diagnostics))
            .unwrap_or_default(),
        kinds: nodes
            .kinds
            .map(|node| read_kinds(node, diagnostics))
            .unwrap_or_default(),
    }
}

/// `kokiri-forest: Kokiri Forest`, one entry per line.
fn read_named(node: &Node, what: &str, diagnostics: &mut Diagnostics) -> Vec<Named> {
    let Value::Map(entries) = &node.value else {
        diagnostics.error(
            &node.position,
            format!("`{what}` maps names to texts, such as `deku-tree: Deku Tree`"),
        );
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|(key, value)| {
            let id: Identifier = read::identifier_from(&key.text, &key.position, diagnostics)?;
            let name: String = read::text(value, diagnostics)?;
            Some(Named { id, name })
        })
        .collect()
}

/// `woth: { name: Way of the Hero, fields: [zone] }`.
fn read_kinds(node: &Node, diagnostics: &mut Diagnostics) -> Vec<HintKind> {
    let Value::Map(entries) = &node.value else {
        diagnostics.error(&node.position, "`hint_kinds` must be a map".to_string());
        return Vec::new();
    };
    let mut kinds: Vec<HintKind> = Vec::new();
    for (key, value) in entries {
        let Some(id) = read::identifier_from(&key.text, &key.position, diagnostics) else {
            continue;
        };
        let Some(mut map) = MapReader::of(value, &format!("the hint kind `{id}`"), diagnostics)
        else {
            continue;
        };
        let name: Option<String> = map
            .required("name", diagnostics)
            .and_then(|name_node| read::text(name_node, diagnostics));
        let fields: Option<Vec<HintField>> = map
            .required("fields", diagnostics)
            .and_then(|fields_node| read_fields(fields_node, diagnostics));
        map.finish(diagnostics);
        if let (Some(name), Some(fields)) = (name, fields) {
            kinds.push(HintKind { id, name, fields });
        }
    }
    kinds
}

const FIELD_NAMES: [&str; 5] = ["zone", "goal", "location", "item", "text"];

fn read_fields(node: &Node, diagnostics: &mut Diagnostics) -> Option<Vec<HintField>> {
    let entries: &[Node] = read::list(node, diagnostics)?;
    let mut fields: Vec<HintField> = Vec::new();
    for entry in entries {
        let written: String = read::text(entry, diagnostics)?;
        let field: HintField = match written.as_str() {
            "zone" => HintField::Zone,
            "goal" => HintField::Goal,
            "location" => HintField::Location,
            "item" => HintField::Item,
            "text" => HintField::Text,
            other => {
                diagnostics.error(
                    &entry.position,
                    with_suggestion(
                        format!(
                            "unknown hint field `{other}`: expected zone, goal, location, item or text"
                        ),
                        other,
                        FIELD_NAMES,
                    ),
                );
                return None;
            }
        };
        fields.push(field);
    }
    Some(fields)
}
