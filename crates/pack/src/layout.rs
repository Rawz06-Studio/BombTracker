//! `layouts/<id>.yaml` (docs/05-format-packs.md §6).

use crate::diagnostic::{Diagnostics, Position};
use crate::read::{self, MapReader};
use crate::yaml::{Key, Node, Value};
use std::collections::BTreeSet;
use tracker_domain::id::{GameId, Identifier, ItemId, LayoutId};
use tracker_domain::layout::{Container, Grid, ItemNode, Layout, LayoutNode, TextNode};

/// What reading a layout needs to know: the items and styles it may use.
pub struct LayoutContext<'a> {
    pub known_items: &'a BTreeSet<ItemId>,
    /// The theme of the layout, already read, and its style names.
    pub theme: Option<&'a Identifier>,
    pub styles: &'a BTreeSet<Identifier>,
}

/// The theme a layout file asks for, read before the layout itself so that
/// its styles are known while reading the nodes.
pub fn theme_of(node: &Node, diagnostics: &mut Diagnostics) -> Option<Identifier> {
    let Value::Map(entries) = &node.value else {
        return None;
    };
    let (_, value) = entries.iter().find(|(key, _)| key.text == "theme")?;
    read::identifier(value, diagnostics)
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
    // Read by `theme_of` before the layout; marked as known here.
    let _theme: Option<&Node> = map.optional("theme");
    let content_node: Option<&Node> = map.required("content", diagnostics);
    map.finish(diagnostics);

    let reader: NodeReader<'_> = NodeReader {
        default_game: default_game.as_ref(),
        context,
    };
    let content: Vec<LayoutNode> = reader.children(content_node?, diagnostics);
    Some(Layout {
        id,
        name: name?,
        theme: context.theme.cloned(),
        content,
    })
}

struct NodeReader<'a> {
    default_game: Option<&'a GameId>,
    context: &'a LayoutContext<'a>,
}

/// The keys written next to the node key, such as `style:` after `item:`.
struct NodeOptions<'a> {
    entries: &'a [(Key, Node)],
    used: Vec<bool>,
}

impl<'a> NodeOptions<'a> {
    fn new(entries: &'a [(Key, Node)]) -> NodeOptions<'a> {
        NodeOptions {
            entries,
            used: vec![false; entries.len()],
        }
    }

    fn take(&mut self, key: &str) -> Option<&'a Node> {
        let index: usize = self
            .entries
            .iter()
            .position(|(entry, _)| entry.text == key)?;
        if let Some(used) = self.used.get_mut(index) {
            *used = true;
        }
        self.entries.get(index).map(|(_, value)| value)
    }

    fn finish(self, diagnostics: &mut Diagnostics) {
        for ((key, _), used) in self.entries.iter().zip(self.used) {
            if !used {
                diagnostics.error(&key.position, format!("unknown key `{}`", key.text));
            }
        }
    }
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
            Value::Text(reference) => self
                .item(reference, &node.position, diagnostics)
                .map(|item| LayoutNode::Item(ItemNode { item, style: None })),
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
    /// same map, such as `- item: hookshot` then `style: big`.
    fn keyed_node(
        &self,
        kind: &Key,
        value: &Node,
        other_keys: &[(Key, Node)],
        diagnostics: &mut Diagnostics,
    ) -> Option<LayoutNode> {
        let mut options: NodeOptions<'_> = NodeOptions::new(other_keys);
        let node: Option<LayoutNode> = self.node_of_kind(kind, value, &mut options, diagnostics);
        options.finish(diagnostics);
        node
    }

    fn node_of_kind(
        &self,
        kind: &Key,
        value: &Node,
        options: &mut NodeOptions<'_>,
        diagnostics: &mut Diagnostics,
    ) -> Option<LayoutNode> {
        match kind.text.as_str() {
            "row" => self.container(value, diagnostics).map(LayoutNode::Row),
            "column" => self.container(value, diagnostics).map(LayoutNode::Column),
            "grid" => self.grid(value, diagnostics).map(LayoutNode::Grid),
            "item" => {
                let style: Option<Identifier> = self.style(options, diagnostics);
                let reference: String = read::text(value, diagnostics)?;
                let item: ItemId = self.item(&reference, &value.position, diagnostics)?;
                Some(LayoutNode::Item(ItemNode { item, style }))
            }
            "text" => {
                let style: Option<Identifier> = self.style(options, diagnostics);
                let text: String = read::text(value, diagnostics)?;
                Some(LayoutNode::Text(TextNode { text, style }))
            }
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

    /// `style: big`: a style of the layout's theme.
    fn style(
        &self,
        options: &mut NodeOptions<'_>,
        diagnostics: &mut Diagnostics,
    ) -> Option<Identifier> {
        let node: &Node = options.take("style")?;
        let style: Identifier = read::identifier(node, diagnostics)?;
        if self.context.styles.contains(&style) {
            return Some(style);
        }
        let message: String = match self.context.theme {
            Some(theme) => {
                format!("unknown style `{style}`: define it under `styles:` in themes/{theme}.yaml")
            }
            None => format!("unknown style `{style}`: the layout has no `theme:`"),
        };
        diagnostics.error(&node.position, message);
        None
    }

    /// `hookshot` (default game) or `mm/hookshot`.
    fn item(
        &self,
        reference: &str,
        position: &Position,
        diagnostics: &mut Diagnostics,
    ) -> Option<ItemId> {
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
        if !self.context.known_items.contains(&id) {
            diagnostics.error(position, format!("unknown item `{id}`"));
            return None;
        }
        Some(id)
    }
}
