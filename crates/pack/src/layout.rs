//! `layouts/<id>.yaml` (docs/05-format-packs.md §6).

use crate::diagnostic::{Diagnostics, Position};
use crate::read::{self, MapReader};
use crate::yaml::{Key, Node, Value};
use std::collections::BTreeSet;
use tracker_domain::id::{GameId, Identifier, ItemId, LayoutId};
use tracker_domain::layout::{Container, Grid, Layout, LayoutNode};

/// What reading a layout needs to know: the items it may refer to.
pub struct LayoutContext<'a> {
    pub known_items: &'a BTreeSet<ItemId>,
}

/// Reads a whole layout file.
pub fn read_layout(
    id: LayoutId,
    node: &Node,
    context: &LayoutContext<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Layout> {
    let file: String = format!("layouts/{}.yaml", id.name());
    let mut map: MapReader<'_> = MapReader::of(node, &file, diagnostics)?;
    let name: Option<String> = map
        .required("name", diagnostics)
        .and_then(|value| read::text(value, diagnostics));
    let default_game: Option<GameId> = map
        .optional("game")
        .and_then(|value| read::identifier(value, diagnostics))
        .map(GameId::new);
    let content_node: Option<&Node> = map.required("content", diagnostics);
    map.finish(diagnostics);

    let reader: NodeReader<'_> = NodeReader {
        default_game: default_game.as_ref(),
        known_items: context.known_items,
    };
    let content: Vec<LayoutNode> = reader.children(content_node?, diagnostics);
    Some(Layout {
        id,
        name: name?,
        content,
    })
}

struct NodeReader<'a> {
    default_game: Option<&'a GameId>,
    known_items: &'a BTreeSet<ItemId>,
}

impl NodeReader<'_> {
    /// A list of nodes.
    fn children(&self, node: &Node, diagnostics: &mut Diagnostics) -> Vec<LayoutNode> {
        let Some(entries) = read::list(node, diagnostics) else {
            return Vec::new();
        };
        entries
            .iter()
            .filter_map(|entry| self.node(entry, diagnostics))
            .collect()
    }

    /// One node: an item name, or a map with a single node key such as `row`.
    fn node(&self, node: &Node, diagnostics: &mut Diagnostics) -> Option<LayoutNode> {
        match &node.value {
            Value::Text(reference) => self.item(reference, &node.position, diagnostics),
            Value::Map(entries) => {
                let Some((kind, value)) = entries.first() else {
                    diagnostics.error(&node.position, "this node is empty".to_string());
                    return None;
                };
                self.keyed_node(
                    kind,
                    value,
                    entries.get(1..).unwrap_or_default(),
                    diagnostics,
                )
            }
            Value::Null
            | Value::Boolean(_)
            | Value::Integer(_)
            | Value::Float(_)
            | Value::List(_) => {
                diagnostics.error(
                    &node.position,
                    format!(
                        "expected an item name or a node such as `row:`, not {}",
                        node.value.kind()
                    ),
                );
                None
            }
        }
    }

    /// A node written as `kind: value`, possibly followed by other keys of the
    /// same map (`- item: hookshot` then `size: 40`, later).
    fn keyed_node(
        &self,
        kind: &Key,
        value: &Node,
        other_keys: &[(Key, Node)],
        diagnostics: &mut Diagnostics,
    ) -> Option<LayoutNode> {
        for (key, _) in other_keys {
            diagnostics.error(&key.position, format!("unknown key `{}`", key.text));
        }
        match kind.text.as_str() {
            "row" => self.container(value, diagnostics).map(LayoutNode::Row),
            "column" => self.container(value, diagnostics).map(LayoutNode::Column),
            "grid" => self.grid(value, diagnostics).map(LayoutNode::Grid),
            "item" => {
                let reference: String = read::text(value, diagnostics)?;
                self.item(&reference, &value.position, diagnostics)
            }
            "text" => read::text(value, diagnostics).map(LayoutNode::Text),
            "spacer" => read::unsigned(value, diagnostics).map(LayoutNode::Spacer),
            unknown => {
                diagnostics.error(
                    &kind.position,
                    format!(
                        "unknown node `{unknown}`: expected row, column, grid, item, text or spacer"
                    ),
                );
                None
            }
        }
    }

    /// `row: [a, b]` or `row: { gap: 8, content: [...] }`.
    fn container(&self, node: &Node, diagnostics: &mut Diagnostics) -> Option<Container> {
        if let Value::List(_) = node.value {
            return Some(Container {
                gap: None,
                children: self.children(node, diagnostics),
            });
        }
        let mut map: MapReader<'_> = MapReader::of(node, "a row or a column", diagnostics)?;
        let gap: Option<u32> = map
            .optional("gap")
            .and_then(|value| read::unsigned(value, diagnostics));
        let content: Option<&Node> = map.required("content", diagnostics);
        map.finish(diagnostics);
        Some(Container {
            gap,
            children: self.children(content?, diagnostics),
        })
    }

    /// `grid: { columns: 6, gap: 4, items: [...] }` (`content` works too).
    fn grid(&self, node: &Node, diagnostics: &mut Diagnostics) -> Option<Grid> {
        let mut map: MapReader<'_> = MapReader::of(node, "a grid", diagnostics)?;
        let columns: Option<u32> = map
            .required("columns", diagnostics)
            .and_then(|value| read::unsigned(value, diagnostics));
        let gap: Option<u32> = map
            .optional("gap")
            .and_then(|value| read::unsigned(value, diagnostics));
        let items: Option<&Node> = map.optional("items");
        let content: Option<&Node> = map.optional("content");
        map.finish(diagnostics);
        let children_node: &Node = match (items, content) {
            (Some(items_node), None) => items_node,
            (None, Some(content_node)) => content_node,
            (Some(items_node), Some(_)) => {
                diagnostics.error(
                    &items_node.position,
                    "a grid has `items` or `content`, not both".to_string(),
                );
                return None;
            }
            (None, None) => {
                diagnostics.error(&node.position, "a grid needs `items`".to_string());
                return None;
            }
        };
        let children: Vec<LayoutNode> = self.children(children_node, diagnostics);
        match Grid::new(columns?, gap, children) {
            Ok(grid) => Some(grid),
            Err(_) => {
                diagnostics.error(
                    &node.position,
                    "a grid needs at least one column".to_string(),
                );
                None
            }
        }
    }

    /// `hookshot` (default game) or `mm/hookshot`.
    fn item(
        &self,
        reference: &str,
        position: &Position,
        diagnostics: &mut Diagnostics,
    ) -> Option<LayoutNode> {
        let (game, name): (GameId, Identifier) = match reference.split_once('/') {
            Some((game_name, item_name)) => (
                GameId::new(read::identifier_from(game_name, position, diagnostics)?),
                read::identifier_from(item_name, position, diagnostics)?,
            ),
            None => {
                let Some(game) = self.default_game else {
                    diagnostics.error(
                        position,
                        format!(
                            "`{reference}` has no game: add `game:` to the layout, or write `game/{reference}`"
                        ),
                    );
                    return None;
                };
                (
                    game.clone(),
                    read::identifier_from(reference, position, diagnostics)?,
                )
            }
        };
        let id: ItemId = ItemId::new(game, name);
        if !self.known_items.contains(&id) {
            diagnostics.error(position, format!("unknown item `{id}`"));
            return None;
        }
        Some(LayoutNode::Item(id))
    }
}
