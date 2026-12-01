//! `layouts/<id>.yaml` and the fragments they include (docs/05-format-packs.md §6).

use crate::diagnostic::{Diagnostics, Position};
use crate::files::PackFiles;
use crate::game::load;
use crate::read::{self, MapReader};
use crate::yaml::{Key, Node, Value};
use std::collections::{BTreeMap, BTreeSet};
use tracker_domain::id::{GameId, Identifier, ItemId, LayoutId};
use tracker_domain::item::ItemDefinition;
use tracker_domain::layout::{Condition, Container, Grid, ItemNode, Layout, LayoutNode, TextNode};

/// What reading a layout needs to know: the items, styles and files it may use.
pub struct LayoutContext<'a> {
    pub items: &'a BTreeMap<ItemId, ItemDefinition>,
    /// The theme of the layout, already read, and its style names.
    pub theme: Option<&'a Identifier>,
    pub styles: &'a BTreeSet<Identifier>,
    /// To read the fragments the layout includes.
    pub files: &'a PackFiles,
}

/// What reading changes: the problems found and the files read.
pub struct ReadState<'a> {
    pub diagnostics: &'a mut Diagnostics,
    pub read_files: &'a mut BTreeSet<String>,
    /// The fragments being included, outermost first, to detect loops.
    include_stack: Vec<Identifier>,
}

impl<'a> ReadState<'a> {
    pub fn new(
        diagnostics: &'a mut Diagnostics,
        read_files: &'a mut BTreeSet<String>,
    ) -> ReadState<'a> {
        ReadState {
            diagnostics,
            read_files,
            include_stack: Vec::new(),
        }
    }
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
    state: &mut ReadState<'_>,
) -> Option<Layout> {
    let mut map: MapReader<'_> = MapReader::of(node, &node.position.file, state.diagnostics)?;
    let name: Option<String> = map
        .required("name", state.diagnostics)
        .and_then(|value| read::text(value, state.diagnostics));
    let default_game: Option<GameId> = map
        .optional("game")
        .and_then(|value| read::identifier(value, state.diagnostics))
        .map(GameId::new);
    // Read by `theme_of` before the layout; marked as known here.
    let _theme: Option<&Node> = map.optional("theme");
    if let Some(fragment) = map.optional("fragment") {
        state.diagnostics.error(
            &fragment.position,
            "a fragment cannot be offered as a layout: remove it from `layouts:` in pack.yaml and `include:` it instead"
                .to_string(),
        );
    }
    let content_node: Option<&Node> = map.required("content", state.diagnostics);
    map.finish(state.diagnostics);

    let reader: NodeReader<'_> = NodeReader {
        default_game: default_game.as_ref(),
        context,
    };
    let content: Vec<LayoutNode> = reader.children(content_node?, state);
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
    /// A list of nodes. An `include` adds every node of its fragment.
    fn children(&self, node: &Node, state: &mut ReadState<'_>) -> Vec<LayoutNode> {
        let Some(entries) = read::list(node, state.diagnostics) else {
            return Vec::new();
        };
        let mut children: Vec<LayoutNode> = Vec::new();
        for entry in entries {
            children.extend(self.node(entry, state));
        }
        children
    }

    /// One entry: an item name, or a map with a node key such as `row`.
    fn node(&self, node: &Node, state: &mut ReadState<'_>) -> Vec<LayoutNode> {
        match &node.value {
            Value::Text(reference) => self
                .item(reference, &node.position, state.diagnostics)
                .map(|item| LayoutNode::Item(ItemNode { item, style: None }))
                .into_iter()
                .collect(),
            Value::Map(entries) => {
                let Some((kind, value)) = entries.first() else {
                    state
                        .diagnostics
                        .error(&node.position, "this node is empty".to_string());
                    return Vec::new();
                };
                let mut options: NodeOptions<'_> =
                    NodeOptions::new(entries.get(1..).unwrap_or_default());
                let condition: Option<Condition> = options
                    .take("visible_if")
                    .and_then(|condition_node| self.condition(condition_node, state.diagnostics));
                let nodes: Vec<LayoutNode> = self.node_of_kind(kind, value, &mut options, state);
                options.finish(state.diagnostics);
                match condition {
                    Some(condition) => nodes
                        .into_iter()
                        .map(|inner| LayoutNode::When(Box::new(condition.clone()), Box::new(inner)))
                        .collect(),
                    None => nodes,
                }
            }
            Value::Null
            | Value::Boolean(_)
            | Value::Integer(_)
            | Value::Float(_)
            | Value::List(_) => {
                state.diagnostics.error(
                    &node.position,
                    format!(
                        "expected an item name or a node such as `row:`, not {}",
                        node.value.kind()
                    ),
                );
                Vec::new()
            }
        }
    }

    fn node_of_kind(
        &self,
        kind: &Key,
        value: &Node,
        options: &mut NodeOptions<'_>,
        state: &mut ReadState<'_>,
    ) -> Vec<LayoutNode> {
        let node: Option<LayoutNode> = match kind.text.as_str() {
            "row" => self.container(value, state).map(LayoutNode::Row),
            "column" => self.container(value, state).map(LayoutNode::Column),
            "grid" => self.grid(value, state).map(LayoutNode::Grid),
            "item" => {
                let style: Option<Identifier> = self.style(options, state.diagnostics);
                read::text(value, state.diagnostics)
                    .and_then(|reference| self.item(&reference, &value.position, state.diagnostics))
                    .map(|item| LayoutNode::Item(ItemNode { item, style }))
            }
            "text" => {
                let style: Option<Identifier> = self.style(options, state.diagnostics);
                read::text(value, state.diagnostics)
                    .map(|text| LayoutNode::Text(TextNode { text, style }))
            }
            "spacer" => read::unsigned(value, state.diagnostics).map(LayoutNode::Spacer),
            "include" => return self.include(value, state),
            unknown => {
                state.diagnostics.error(
                    &kind.position,
                    format!(
                        "unknown node `{unknown}`: expected row, column, grid, item, text, spacer or include"
                    ),
                );
                None
            }
        };
        node.into_iter().collect()
    }

    /// `row: [a, b]` or `row: { gap: 8, content: [...] }`.
    fn container(&self, node: &Node, state: &mut ReadState<'_>) -> Option<Container> {
        if let Value::List(_) = node.value {
            return Some(Container {
                gap: None,
                children: self.children(node, state),
            });
        }
        let mut map: MapReader<'_> = MapReader::of(node, "a row or a column", state.diagnostics)?;
        let gap: Option<u32> = map
            .optional("gap")
            .and_then(|value| read::unsigned(value, state.diagnostics));
        let content: Option<&Node> = map.required("content", state.diagnostics);
        map.finish(state.diagnostics);
        Some(Container {
            gap,
            children: self.children(content?, state),
        })
    }

    /// `grid: { columns: 6, gap: 4, items: [...] }` (`content` works too).
    fn grid(&self, node: &Node, state: &mut ReadState<'_>) -> Option<Grid> {
        let mut map: MapReader<'_> = MapReader::of(node, "a grid", state.diagnostics)?;
        let columns: Option<u32> = map
            .required("columns", state.diagnostics)
            .and_then(|value| read::unsigned(value, state.diagnostics));
        let gap: Option<u32> = map
            .optional("gap")
            .and_then(|value| read::unsigned(value, state.diagnostics));
        let items: Option<&Node> = map.optional("items");
        let content: Option<&Node> = map.optional("content");
        map.finish(state.diagnostics);
        let children_node: &Node = match (items, content) {
            (Some(items_node), None) => items_node,
            (None, Some(content_node)) => content_node,
            (Some(items_node), Some(_)) => {
                state.diagnostics.error(
                    &items_node.position,
                    "a grid has `items` or `content`, not both".to_string(),
                );
                return None;
            }
            (None, None) => {
                state
                    .diagnostics
                    .error(&node.position, "a grid needs `items`".to_string());
                return None;
            }
        };
        let children: Vec<LayoutNode> = self.children(children_node, state);
        match Grid::new(columns?, gap, children) {
            Ok(grid) => Some(grid),
            Err(_) => {
                state.diagnostics.error(
                    &node.position,
                    "a grid needs at least one column".to_string(),
                );
                None
            }
        }
    }

    /// `include: medallions` adds the nodes of `layouts/medallions.yaml`,
    /// which starts with `fragment: true`.
    fn include(&self, value: &Node, state: &mut ReadState<'_>) -> Vec<LayoutNode> {
        let Some(name) = read::identifier(value, state.diagnostics) else {
            return Vec::new();
        };
        if state.include_stack.contains(&name) {
            let chain: Vec<&str> = state
                .include_stack
                .iter()
                .map(Identifier::as_str)
                .chain(std::iter::once(name.as_str()))
                .collect();
            state.diagnostics.error(
                &value.position,
                format!("these fragments include each other: {}", chain.join(" → ")),
            );
            return Vec::new();
        }
        let path: String = format!("layouts/{name}.yaml");
        let Some(fragment) = load(
            &path,
            self.context.files,
            state.read_files,
            state.diagnostics,
        ) else {
            return Vec::new();
        };
        let Some(mut map) = MapReader::of(&fragment, &path, state.diagnostics) else {
            return Vec::new();
        };
        let is_fragment: bool = map
            .optional("fragment")
            .is_some_and(|flag| flag.value == Value::Boolean(true));
        let game: Option<GameId> = map
            .optional("game")
            .and_then(|game_node| read::identifier(game_node, state.diagnostics))
            .map(GameId::new);
        let content: Option<&Node> = map.required("content", state.diagnostics);
        map.finish(state.diagnostics);
        if !is_fragment {
            state.diagnostics.error(
                &value.position,
                format!("`{name}` is not a fragment: start {path} with `fragment: true`"),
            );
            return Vec::new();
        }
        let Some(content) = content else {
            return Vec::new();
        };
        // The fragment uses its own default game, or the one of the includer.
        let reader: NodeReader<'_> = NodeReader {
            default_game: game.as_ref().or(self.default_game),
            context: self.context,
        };
        state.include_stack.push(name);
        let nodes: Vec<LayoutNode> = reader.children(content, state);
        state.include_stack.pop();
        nodes
    }

    /// `visible_if:` (docs/05-format-packs.md §6.3).
    fn condition(&self, node: &Node, diagnostics: &mut Diagnostics) -> Option<Condition> {
        let mut map: MapReader<'_> = MapReader::of(node, "a condition", diagnostics)?;
        if let Some(inner) = map.optional("not") {
            map.finish(diagnostics);
            return self
                .condition(inner, diagnostics)
                .map(|condition| Condition::Not(Box::new(condition)));
        }
        if let Some(list) = map.optional("all") {
            map.finish(diagnostics);
            return self.conditions(list, diagnostics).map(Condition::All);
        }
        if let Some(list) = map.optional("any") {
            map.finish(diagnostics);
            return self.conditions(list, diagnostics).map(Condition::Any);
        }
        if let Some(setting) = map.optional("setting") {
            map.finish(diagnostics);
            let written: String = read::text(setting, diagnostics)?;
            diagnostics.error(
                &setting.position,
                format!("unknown setting `{written}`: the game declares no settings"),
            );
            return None;
        }
        let Some(item_node) = map.optional("item") else {
            map.finish(diagnostics);
            diagnostics.error(
                &node.position,
                "a condition starts with `item`, `setting`, `not`, `all` or `any`".to_string(),
            );
            return None;
        };
        let at_least: Option<&Node> = map.optional("at_least");
        let mark: Option<&Node> = map.optional("mark");
        map.finish(diagnostics);
        let reference: String = read::text(item_node, diagnostics)?;
        let item: ItemId = self.item(&reference, &item_node.position, diagnostics)?;
        match (at_least, mark) {
            (Some(at_least_node), Some(_)) => {
                diagnostics.error(
                    &at_least_node.position,
                    "a condition has `at_least` or `mark`, not both".to_string(),
                );
                None
            }
            (Some(at_least_node), None) => {
                let minimum: u32 = read::unsigned(at_least_node, diagnostics)?;
                Some(Condition::Item {
                    item,
                    at_least: Some(minimum),
                })
            }
            (None, Some(mark_node)) => self.mark_condition(item, mark_node, diagnostics),
            (None, None) => Some(Condition::Item {
                item,
                at_least: None,
            }),
        }
    }

    fn conditions(&self, node: &Node, diagnostics: &mut Diagnostics) -> Option<Vec<Condition>> {
        let entries: &[Node] = read::list(node, diagnostics)?;
        let mut conditions: Vec<Condition> = Vec::new();
        for entry in entries {
            conditions.push(self.condition(entry, diagnostics)?);
        }
        Some(conditions)
    }

    /// `mark: { mode: mq }`: a mark of the item and one of its values.
    fn mark_condition(
        &self,
        item: ItemId,
        node: &Node,
        diagnostics: &mut Diagnostics,
    ) -> Option<Condition> {
        let Value::Map(entries) = &node.value else {
            diagnostics.error(
                &node.position,
                "write the mark as `{ mode: mq }`".to_string(),
            );
            return None;
        };
        let [(mark_key, value_node)] = entries.as_slice() else {
            diagnostics.error(
                &node.position,
                "a condition checks a single mark".to_string(),
            );
            return None;
        };
        let definition: &ItemDefinition = self.context.items.get(&item)?;
        let Some(mark) = definition
            .marks()
            .iter()
            .position(|candidate| candidate.name().as_str() == mark_key.text)
        else {
            diagnostics.error(
                &mark_key.position,
                format!("the item `{item}` has no mark `{}`", mark_key.text),
            );
            return None;
        };
        let written: String = read::text(value_node, diagnostics)?;
        let value: Option<usize> = definition.marks().get(mark).and_then(|found| {
            found
                .values()
                .iter()
                .position(|candidate| candidate.id.as_str() == written)
        });
        let Some(value) = value else {
            diagnostics.error(
                &value_node.position,
                format!("the mark `{}` has no value `{written}`", mark_key.text),
            );
            return None;
        };
        Some(Condition::Mark {
            item,
            mark,
            value: u32::try_from(value).ok()?,
        })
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
        if !self.context.items.contains_key(&id) {
            diagnostics.error(position, format!("unknown item `{id}`"));
            return None;
        }
        Some(id)
    }
}
