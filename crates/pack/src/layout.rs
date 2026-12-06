//! `layouts/<id>.yaml` and the fragments they include (docs/05-format-packs.md §6).

use crate::background::{BackgroundFile, NamedSlot};
use crate::diagnostic::{Diagnostics, Position};
use crate::files::PackFiles;
use crate::game::{find_item_image, load};
use crate::images::{ImageSource, Sheets};
use crate::read::{self, MapReader};
use crate::suggest::with_suggestion;
use crate::yaml::{Key, Node, Value};
use std::collections::{BTreeMap, BTreeSet};
use tracker_domain::asset::Image;
use tracker_domain::hint::{HintCatalog, HintField};
use tracker_domain::id::{GameId, Identifier, ItemId, LayoutId, PackId};
use tracker_domain::item::ItemDefinition;
use tracker_domain::layout::{
    Action, Align, Condition, Container, Grid, HintLines, HintsNode, ImageNode, ItemActions,
    ItemNode, Layout, LayoutBody, LayoutNode, LinkLabel, LinkNode, NoteNode, Place, PopupNode,
    TextNode,
};

/// What reading a layout needs to know: the items, styles and files it may use.
pub struct LayoutContext<'a> {
    pub items: &'a BTreeMap<ItemId, ItemDefinition>,
    /// The hint kinds and lists of each game, for hint lists.
    pub hint_catalogs: &'a BTreeMap<GameId, HintCatalog>,
    /// The theme of the layout, already read, and its style names.
    pub theme: Option<&'a Identifier>,
    pub styles: &'a BTreeSet<Identifier>,
    /// To read the fragments the layout includes and find its images.
    pub files: &'a PackFiles,
    pub pack: &'a PackId,
    /// The background the layout asks for, already read (`None` when it
    /// asks for none, or when it could not be read).
    pub background: Option<&'a BackgroundFile>,
}

/// The slot of an entry without `slot:`: the name of its item.
fn default_slot(
    node: &LayoutNode,
    position: &Position,
    diagnostics: &mut Diagnostics,
) -> Option<Identifier> {
    match node {
        LayoutNode::Item(item) => Some(item.item.name().clone()),
        LayoutNode::When(_, inner) => default_slot(inner, position, diagnostics),
        LayoutNode::Row(_)
        | LayoutNode::Column(_)
        | LayoutNode::Grid(_)
        | LayoutNode::Text(_)
        | LayoutNode::Spacer(_)
        | LayoutNode::Image(_)
        | LayoutNode::Link(_)
        | LayoutNode::Note(_)
        | LayoutNode::Popup(_)
        | LayoutNode::Hints(_) => {
            diagnostics.error(
                position,
                "only an item goes in the slot of its name: add `slot:`".to_string(),
            );
            None
        }
    }
}

/// A slot left empty is allowed, but may be a forgotten line.
fn warn_about_empty_slots(
    slots: &[NamedSlot],
    places: &[Place],
    position: &Position,
    diagnostics: &mut Diagnostics,
) {
    for slot in slots {
        if !places.iter().any(|place| place.slot == slot.name) {
            diagnostics.warning(
                position,
                format!("the slot `{}` of the background is left empty", slot.name),
            );
        }
    }
}

/// Every node key, for suggestions.
const NODE_KINDS: [&str; 12] = [
    "row", "column", "grid", "item", "text", "spacer", "image", "link", "note", "popup", "hints",
    "include",
];

/// The number of lines of a free hint list that does not say.
const DEFAULT_HINT_LINES: u32 = 5;

/// The number of lines of a note that does not say.
const DEFAULT_NOTE_LINES: u32 = 3;

/// The width of a note that does not say, in logical units.
const DEFAULT_NOTE_WIDTH: u32 = 240;

/// The width of a hint list that does not say, in logical units.
const DEFAULT_HINTS_WIDTH: u32 = 300;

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

/// The background a layout file asks for, with where it is written, read
/// before the layout itself so that its slots are known.
pub fn background_of(node: &Node, diagnostics: &mut Diagnostics) -> Option<(Identifier, Position)> {
    let Value::Map(entries) = &node.value else {
        return None;
    };
    let (_, value) = entries.iter().find(|(key, _)| key.text == "background")?;
    read::identifier(value, diagnostics).map(|name| (name, value.position.clone()))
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
    if let Some(resize) = map.optional("resize") {
        state.diagnostics.error(
            &resize.position,
            "layouts keep their size and the player zooms them: remove `resize`".to_string(),
        );
    }
    // Read by `theme_of` before the layout; marked as known here.
    let _theme: Option<&Node> = map.optional("theme");
    if let Some(fragment) = map.optional("fragment") {
        state.diagnostics.error(
            &fragment.position,
            "a fragment cannot be offered as a layout: remove it from `layouts:` in pack.yaml and `include:` it instead"
                .to_string(),
        );
    }
    // Read by `background_of` before the layout; marked as known here.
    let background_node: Option<&Node> = map.optional("background");
    let content_node: Option<&Node> = map.optional("content");
    let place_node: Option<&Node> = map.optional("place");
    map.finish(state.diagnostics);

    let reader: NodeReader<'_> = NodeReader {
        default_game: default_game.as_ref(),
        context,
    };
    let body: LayoutBody = match (content_node, place_node) {
        (Some(content), None) => LayoutBody::Flow {
            background: context
                .background
                .map(|background| background.background.clone()),
            content: reader.children(content, state),
        },
        (None, Some(place)) => {
            let Some(background) = context.background else {
                if background_node.is_none() {
                    state.diagnostics.error(
                        &place.position,
                        "`place` puts nodes in the slots of a background: add `background:`"
                            .to_string(),
                    );
                }
                return None;
            };
            LayoutBody::Placed {
                background: background.background.clone(),
                places: reader.places(place, background, state),
            }
        }
        (Some(content), Some(_)) => {
            state.diagnostics.error(
                &content.position,
                "a layout has `content` or `place`, not both".to_string(),
            );
            return None;
        }
        (None, None) => {
            state.diagnostics.error(
                &node.position,
                "a layout needs `content` (rows and grids) or `place` (the slots of its background)"
                    .to_string(),
            );
            return None;
        }
    };
    Some(Layout {
        id,
        name: name?,
        theme: context.theme.cloned(),
        body,
    })
}

struct NodeReader<'a> {
    default_game: Option<&'a GameId>,
    context: &'a LayoutContext<'a>,
}

/// What a layout expects from a fragment it includes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FragmentBody {
    /// Nodes, included in `content:`.
    Content,
    /// Entries of `place:`, included in `place:`.
    Place,
}

/// A fragment read for an include.
struct Fragment {
    name: Identifier,
    game: Option<GameId>,
    body: Node,
}

/// The fragment named by an entry written `- include: name`, if it is one.
fn included_fragment(entry: &Node) -> Option<&Node> {
    let Value::Map(entries) = &entry.value else {
        return None;
    };
    match entries.as_slice() {
        [(key, value)] if key.text == "include" => Some(value),
        _ => None,
    }
}

/// The keys written next to the node key, such as `style:` after `item:`.
struct NodeOptions<'a> {
    entries: &'a [(Key, Node)],
    used: Vec<bool>,
    known_keys: Vec<String>,
}

impl<'a> NodeOptions<'a> {
    fn new(entries: &'a [(Key, Node)]) -> NodeOptions<'a> {
        NodeOptions {
            entries,
            used: vec![false; entries.len()],
            known_keys: vec!["visible_if".to_string()],
        }
    }

    fn take(&mut self, key: &str) -> Option<&'a Node> {
        self.known_keys.push(key.to_string());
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
                let message: String = with_suggestion(
                    format!("unknown key `{}`", key.text),
                    &key.text,
                    self.known_keys.iter().map(String::as_str),
                );
                diagnostics.error(&key.position, message);
            }
        }
    }
}

impl NodeReader<'_> {
    /// `place:`: each entry goes in a slot of the background
    /// (docs/05-format-packs.md §6.6).
    fn places(
        &self,
        node: &Node,
        background: &BackgroundFile,
        state: &mut ReadState<'_>,
    ) -> Vec<Place> {
        let Some(entries) = read::list(node, state.diagnostics) else {
            return Vec::new();
        };
        let mut places: Vec<Place> = Vec::new();
        self.fill_places(entries, background, &mut places, state);
        warn_about_empty_slots(
            &background.slots,
            &places,
            &node.position,
            state.diagnostics,
        );
        places
    }

    /// Adds the entries of a `place:` list, and those of the fragments it
    /// includes, to `places`.
    fn fill_places(
        &self,
        entries: &[Node],
        background: &BackgroundFile,
        places: &mut Vec<Place>,
        state: &mut ReadState<'_>,
    ) {
        for entry in entries {
            if let Some(included) = included_fragment(entry) {
                self.include_places(included, background, places, state);
                continue;
            }
            let Some((slot_name, slot_position, placed)) = self.place(entry, state) else {
                continue;
            };
            let Some(slot) = background.slot(&slot_name) else {
                let message: String = with_suggestion(
                    format!("the background has no slot `{slot_name}`"),
                    slot_name.as_str(),
                    background.slots.iter().map(|slot| slot.name.as_str()),
                );
                state.diagnostics.error(&slot_position, message);
                continue;
            };
            if places.iter().any(|place| place.slot == slot_name) {
                state.diagnostics.error(
                    &slot_position,
                    format!("the slot `{slot_name}` is already used"),
                );
                continue;
            }
            places.push(Place {
                slot: slot_name,
                area: slot.area,
                node: placed,
                adjustments: slot.adjustments.clone(),
            });
        }
    }

    /// `- include: equipment` in `place:` adds the `place:` entries of a
    /// fragment (docs/05-format-packs.md §6.6).
    fn include_places(
        &self,
        value: &Node,
        background: &BackgroundFile,
        places: &mut Vec<Place>,
        state: &mut ReadState<'_>,
    ) {
        let Some(fragment) = self.fragment(value, FragmentBody::Place, state) else {
            return;
        };
        let Some(entries) = read::list(&fragment.body, state.diagnostics) else {
            return;
        };
        let reader: NodeReader<'_> = NodeReader {
            default_game: fragment.game.as_ref().or(self.default_game),
            context: self.context,
        };
        state.include_stack.push(fragment.name);
        reader.fill_places(entries, background, places, state);
        state.include_stack.pop();
    }

    /// One entry of `place:`: `hookshot`, `{ slot: bottle-1, item: bottle }`
    /// or `{ slot: notes, content: [...] }`. Returns the slot, where it is
    /// written and the node to put in it.
    fn place(
        &self,
        entry: &Node,
        state: &mut ReadState<'_>,
    ) -> Option<(Identifier, Position, LayoutNode)> {
        let Value::Map(entries) = &entry.value else {
            let placed: LayoutNode = self.single(entry, state)?;
            let slot: Identifier = default_slot(&placed, &entry.position, state.diagnostics)?;
            return Some((slot, entry.position.clone(), placed));
        };
        let slot_entry: Option<&(Key, Node)> = entries.iter().find(|(key, _)| key.text == "slot");
        let rest: Vec<(Key, Node)> = entries
            .iter()
            .filter(|(key, _)| key.text != "slot")
            .cloned()
            .collect();
        let placed: LayoutNode = match rest.first() {
            Some((key, content)) if key.text == "content" => {
                if let Some((extra, _)) = rest.get(1) {
                    state.diagnostics.error(
                        &extra.position,
                        format!("unknown key `{}` next to `content`", extra.text),
                    );
                }
                LayoutNode::Column(Container {
                    gap: None,
                    align: None,
                    children: self.children(content, state),
                })
            }
            Some(_) | None => {
                let without_slot: Node = Node {
                    value: Value::Map(rest),
                    position: entry.position.clone(),
                };
                self.single(&without_slot, state)?
            }
        };
        match slot_entry {
            Some((_, slot_node)) => {
                let slot: Identifier = read::identifier(slot_node, state.diagnostics)?;
                Some((slot, slot_node.position.clone(), placed))
            }
            None => {
                let slot: Identifier = default_slot(&placed, &entry.position, state.diagnostics)?;
                Some((slot, entry.position.clone(), placed))
            }
        }
    }

    /// A node that must stay a single node: an `include` may give several.
    fn single(&self, node: &Node, state: &mut ReadState<'_>) -> Option<LayoutNode> {
        let mut nodes: Vec<LayoutNode> = self.node(node, state);
        if nodes.len() > 1 {
            return Some(LayoutNode::Column(Container {
                gap: None,
                align: None,
                children: nodes,
            }));
        }
        nodes.pop()
    }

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
                .map(|item| {
                    LayoutNode::Item(ItemNode {
                        item,
                        style: None,
                        actions: ItemActions::standard(),
                    })
                })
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
            "item" => self
                .item_node(value, options, ItemActions::standard(), state.diagnostics)
                .map(LayoutNode::Item),
            "image" => {
                let size: Option<u32> = options
                    .take("size")
                    .and_then(|size_node| read::unsigned(size_node, state.diagnostics));
                self.image(value, state.diagnostics)
                    .map(|image| LayoutNode::Image(ImageNode { image, size }))
            }
            "link" => self
                .link(value, options, state.diagnostics)
                .map(LayoutNode::Link),
            "note" => {
                let lines: u32 = options
                    .take("lines")
                    .and_then(|lines_node| read::unsigned(lines_node, state.diagnostics))
                    .unwrap_or(DEFAULT_NOTE_LINES);
                let width: u32 = options
                    .take("width")
                    .and_then(|width_node| read::unsigned(width_node, state.diagnostics))
                    .unwrap_or(DEFAULT_NOTE_WIDTH);
                read::identifier(value, state.diagnostics)
                    .map(|note| LayoutNode::Note(NoteNode { note, lines, width }))
            }
            "popup" => self.popup(value, state).map(LayoutNode::Popup),
            "hints" => self.hints(value, state.diagnostics).map(LayoutNode::Hints),
            "text" => {
                let style: Option<Identifier> = self.style(options, state.diagnostics);
                read::text(value, state.diagnostics)
                    .map(|text| LayoutNode::Text(TextNode { text, style }))
            }
            "spacer" => read::unsigned(value, state.diagnostics).map(LayoutNode::Spacer),
            "include" => return self.include(value, state),
            unknown => {
                let message: String = with_suggestion(
                    format!(
                        "unknown node `{unknown}`: expected row, column, grid, item, text, spacer, image, link, note, popup, hints or include"
                    ),
                    unknown,
                    NODE_KINDS,
                );
                state.diagnostics.error(&kind.position, message);
                None
            }
        };
        node.into_iter().collect()
    }

    /// `item: hookshot`, with the options `style:` and `on:`.
    fn item_node(
        &self,
        value: &Node,
        options: &mut NodeOptions<'_>,
        actions: ItemActions,
        diagnostics: &mut Diagnostics,
    ) -> Option<ItemNode> {
        let style: Option<Identifier> = self.style(options, diagnostics);
        let actions: ItemActions = match options.take("on") {
            Some(on) => read_actions(on, actions, diagnostics),
            None => actions,
        };
        let reference: String = read::text(value, diagnostics)?;
        let item: ItemId = self.item(&reference, &value.position, diagnostics)?;
        Some(ItemNode {
            item,
            style,
            actions,
        })
    }

    /// A decorative image of the pack, found by name.
    fn image(&self, value: &Node, diagnostics: &mut Diagnostics) -> Option<Image> {
        let name: String = read::text(value, diagnostics)?;
        let sheets: Sheets = Sheets::new();
        let source: ImageSource<'_> = ImageSource {
            pack: self.context.pack,
            game: self.default_game,
            files: self.context.files,
            sheets: &sheets,
        };
        find_item_image(&name, &value.position, &source, diagnostics)
    }

    /// `link: https://...` with `text:` or `image:`.
    fn link(
        &self,
        value: &Node,
        options: &mut NodeOptions<'_>,
        diagnostics: &mut Diagnostics,
    ) -> Option<LinkNode> {
        // Options first, so they are not reported as unknown on an early return.
        let text: Option<&Node> = options.take("text");
        let image: Option<&Node> = options.take("image");
        let url: String = read::text(value, diagnostics)?;
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            diagnostics.error(
                &value.position,
                "a link starts with https:// or http://".to_string(),
            );
            return None;
        }
        let label: LinkLabel = match (text, image) {
            (Some(text_node), None) => LinkLabel::Text(read::text(text_node, diagnostics)?),
            (None, Some(image_node)) => LinkLabel::Image(self.image(image_node, diagnostics)?),
            (Some(text_node), Some(_)) => {
                diagnostics.error(
                    &text_node.position,
                    "a link shows a `text` or an `image`, not both".to_string(),
                );
                return None;
            }
            (None, None) => {
                diagnostics.error(
                    &value.position,
                    "a link needs a `text` or an `image` next to it".to_string(),
                );
                return None;
            }
        };
        Some(LinkNode { url, label })
    }

    /// `popup: { trigger: bottle, content: [...] }`. A left click on the
    /// trigger opens the popup, unless its `on:` says otherwise.
    fn popup(&self, node: &Node, state: &mut ReadState<'_>) -> Option<PopupNode> {
        let mut map: MapReader<'_> = MapReader::of(node, "a popup", state.diagnostics)?;
        let trigger_node: Option<&Node> = map.required("trigger", state.diagnostics);
        let content: Option<&Node> = map.required("content", state.diagnostics);
        map.finish(state.diagnostics);
        let mut actions: ItemActions = ItemActions::standard();
        actions.left_click = Action::TogglePopup;
        let trigger_node: &Node = trigger_node?;
        let trigger: ItemNode = match &trigger_node.value {
            Value::Map(entries) => {
                let Some((kind, value)) = entries.first() else {
                    state
                        .diagnostics
                        .error(&trigger_node.position, "the trigger is empty".to_string());
                    return None;
                };
                if kind.text != "item" {
                    state.diagnostics.error(
                        &kind.position,
                        "the trigger of a popup is an item: write `item: name`".to_string(),
                    );
                    return None;
                }
                let mut options: NodeOptions<'_> =
                    NodeOptions::new(entries.get(1..).unwrap_or_default());
                let trigger: Option<ItemNode> =
                    self.item_node(value, &mut options, actions, state.diagnostics);
                options.finish(state.diagnostics);
                trigger?
            }
            Value::Null
            | Value::Boolean(_)
            | Value::Integer(_)
            | Value::Float(_)
            | Value::Text(_)
            | Value::List(_) => {
                let mut no_options: NodeOptions<'_> = NodeOptions::new(&[]);
                self.item_node(trigger_node, &mut no_options, actions, state.diagnostics)?
            }
        };
        Some(PopupNode {
            trigger,
            content: self.children(content?, state),
        })
    }

    /// `hints: [woth]` or `hints: { list, kinds, max, locations }`
    /// (docs/05-format-packs.md §6.2).
    fn hints(&self, node: &Node, diagnostics: &mut Diagnostics) -> Option<HintsNode> {
        let Some(game) = self.default_game else {
            diagnostics.error(
                &node.position,
                "a hint list needs the `game:` of its layout".to_string(),
            );
            return None;
        };
        let catalog: &HintCatalog = self.context.hint_catalogs.get(game)?;
        let options: HintListOptions<'_> = match &node.value {
            Value::List(_) => HintListOptions {
                kinds: node,
                list: None,
                max: None,
                locations: None,
                width: None,
            },
            Value::Null
            | Value::Boolean(_)
            | Value::Integer(_)
            | Value::Float(_)
            | Value::Text(_)
            | Value::Map(_) => {
                let mut map: MapReader<'_> = MapReader::of(node, "a hint list", diagnostics)?;
                let kinds: Option<&Node> = map.required("kinds", diagnostics);
                let list: Option<&Node> = map.optional("list");
                let max: Option<&Node> = map.optional("max");
                let locations: Option<&Node> = map.optional("locations");
                let width: Option<&Node> = map.optional("width");
                map.finish(diagnostics);
                HintListOptions {
                    kinds: kinds?,
                    list,
                    max,
                    locations,
                    width,
                }
            }
        };
        let kinds: Vec<Identifier> = hint_kinds(options.kinds, catalog, diagnostics)?;
        let first_kind: Identifier = kinds.first().cloned()?;
        let list: Identifier = match options.list {
            Some(list) => read::identifier(list, diagnostics)?,
            None => first_kind.clone(),
        };
        let lines: HintLines = match (options.locations, options.max) {
            (Some(locations), _) => HintLines::Locations(fixed_locations(
                locations,
                &first_kind,
                catalog,
                diagnostics,
            )?),
            (None, Some(max)) => HintLines::Free(read::unsigned(max, diagnostics)?),
            (None, None) => HintLines::Free(DEFAULT_HINT_LINES),
        };
        let width: u32 = match options.width {
            Some(width) => read::unsigned(width, diagnostics)?,
            None => DEFAULT_HINTS_WIDTH,
        };
        Some(HintsNode {
            list,
            game: game.clone(),
            kinds,
            lines,
            width,
        })
    }

    /// `row: [a, b]` or `row: { gap: 8, align: center, content: [...] }`.
    fn container(&self, node: &Node, state: &mut ReadState<'_>) -> Option<Container> {
        if let Value::List(_) = node.value {
            return Some(Container {
                gap: None,
                align: None,
                children: self.children(node, state),
            });
        }
        let mut map: MapReader<'_> = MapReader::of(node, "a row or a column", state.diagnostics)?;
        let gap: Option<u32> = map
            .optional("gap")
            .and_then(|value| read::unsigned(value, state.diagnostics));
        let align: Option<Align> = map
            .optional("align")
            .and_then(|value| read_align(value, state.diagnostics));
        let content: Option<&Node> = map.required("content", state.diagnostics);
        map.finish(state.diagnostics);
        Some(Container {
            gap,
            align,
            children: self.children(content?, state),
        })
    }

    /// `grid: { columns: 6, gap: 4, items: [...] }` (`content` works too).
    fn grid(&self, node: &Node, state: &mut ReadState<'_>) -> Option<Grid> {
        let mut map: MapReader<'_> = MapReader::of(node, "a grid", state.diagnostics)?;
        let columns: Option<u32> = map
            .required("columns", state.diagnostics)
            .and_then(|value| grid_columns(value, state.diagnostics));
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
        let Some(fragment) = self.fragment(value, FragmentBody::Content, state) else {
            return Vec::new();
        };
        // The fragment uses its own default game, or the one of the includer.
        let reader: NodeReader<'_> = NodeReader {
            default_game: fragment.game.as_ref().or(self.default_game),
            context: self.context,
        };
        state.include_stack.push(fragment.name);
        let nodes: Vec<LayoutNode> = reader.children(&fragment.body, state);
        state.include_stack.pop();
        nodes
    }

    /// Reads the fragment named by `value`: its default game and the body the
    /// includer expects, `content:` or `place:`.
    fn fragment(
        &self,
        value: &Node,
        expected: FragmentBody,
        state: &mut ReadState<'_>,
    ) -> Option<Fragment> {
        let name: Identifier = read::identifier(value, state.diagnostics)?;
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
            return None;
        }
        let path: String = format!("layouts/{name}.yaml");
        let file: Node = load(
            &path,
            self.context.files,
            state.read_files,
            state.diagnostics,
        )?;
        let mut map: MapReader<'_> = MapReader::of(&file, &path, state.diagnostics)?;
        let is_fragment: bool = map
            .optional("fragment")
            .is_some_and(|flag| flag.value == Value::Boolean(true));
        let game: Option<GameId> = map
            .optional("game")
            .and_then(|game_node| read::identifier(game_node, state.diagnostics))
            .map(GameId::new);
        let content: Option<&Node> = map.optional("content");
        let place: Option<&Node> = map.optional("place");
        map.finish(state.diagnostics);
        if !is_fragment {
            state.diagnostics.error(
                &value.position,
                format!("`{name}` is not a fragment: start {path} with `fragment: true`"),
            );
            return None;
        }
        let body: &Node = match (expected, content, place) {
            (FragmentBody::Content, Some(body), None) | (FragmentBody::Place, None, Some(body)) => {
                body
            }
            (FragmentBody::Content, None, Some(_)) => {
                state.diagnostics.error(
                    &value.position,
                    format!("`{name}` fills the slots of a background: include it in `place:`"),
                );
                return None;
            }
            (FragmentBody::Place, Some(_), None) => {
                state.diagnostics.error(
                    &value.position,
                    format!("`{name}` has `content`, not `place`: include it in `content:`"),
                );
                return None;
            }
            (FragmentBody::Content | FragmentBody::Place, Some(_), Some(_)) => {
                state.diagnostics.error(
                    &value.position,
                    format!("{path} has `content` or `place`, not both"),
                );
                return None;
            }
            (FragmentBody::Content | FragmentBody::Place, None, None) => {
                state.diagnostics.error(
                    &value.position,
                    format!("{path} needs `content` or `place`"),
                );
                return None;
            }
        };
        Some(Fragment {
            name,
            game,
            body: body.clone(),
        })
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
            Some(theme) => with_suggestion(
                format!(
                    "unknown style `{style}`: define it under `styles:` in themes/{theme}.yaml"
                ),
                style.as_str(),
                self.context.styles.iter().map(Identifier::as_str),
            ),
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
            let same_game = self
                .context
                .items
                .keys()
                .filter(|known| known.game() == id.game())
                .map(|known| known.name().as_str());
            let message: String = with_suggestion(
                format!("unknown item `{id}`"),
                id.name().as_str(),
                same_game,
            );
            diagnostics.error(position, message);
            return None;
        }
        Some(id)
    }
}

/// `on: { left_click: retreat, right_click: advance }` (docs/05-format-packs.md §6.2).
fn read_actions(
    node: &Node,
    mut actions: ItemActions,
    diagnostics: &mut Diagnostics,
) -> ItemActions {
    let Some(mut map) = MapReader::of(node, "`on`", diagnostics) else {
        return actions;
    };
    let inputs: [(&str, &mut Action); 5] = [
        ("left_click", &mut actions.left_click),
        ("right_click", &mut actions.right_click),
        ("middle_click", &mut actions.middle_click),
        ("wheel_up", &mut actions.wheel_up),
        ("wheel_down", &mut actions.wheel_down),
    ];
    for (input, action) in inputs {
        if let Some(value) = map.optional(input)
            && let Some(chosen) = read_action(value, diagnostics)
        {
            *action = chosen;
        }
    }
    map.finish(diagnostics);
    actions
}

fn read_action(node: &Node, diagnostics: &mut Diagnostics) -> Option<Action> {
    let written: String = read::text(node, diagnostics)?;
    match written.as_str() {
        "advance" => Some(Action::Advance),
        "retreat" => Some(Action::Retreat),
        "cycle_mark" => Some(Action::CycleMark),
        "cycle_mark_back" => Some(Action::CycleMarkBack),
        "scroll_forward" => Some(Action::ScrollForward),
        "scroll_back" => Some(Action::ScrollBack),
        "toggle_popup" => Some(Action::TogglePopup),
        "nothing" => Some(Action::Nothing),
        other => {
            diagnostics.error(
                &node.position,
                format!(
                    "unknown action `{other}`: expected advance, retreat, cycle_mark, cycle_mark_back, scroll_forward, scroll_back, toggle_popup or nothing"
                ),
            );
            None
        }
    }
}

/// `columns: 6`. Layouts keep their size, so there is no `columns: auto`.
fn grid_columns(node: &Node, diagnostics: &mut Diagnostics) -> Option<u32> {
    if node.value == Value::Text("auto".to_string()) {
        diagnostics.error(
            &node.position,
            "layouts keep their size, so a grid has a number of columns: write it, like `columns: 6`"
                .to_string(),
        );
        return None;
    }
    read::unsigned(node, diagnostics)
}

/// `align: start`, `center` or `end`.
fn read_align(node: &Node, diagnostics: &mut Diagnostics) -> Option<Align> {
    let written: String = read::text(node, diagnostics)?;
    match written.as_str() {
        "start" => Some(Align::Start),
        "center" => Some(Align::Center),
        "end" => Some(Align::End),
        other => {
            diagnostics.error(
                &node.position,
                with_suggestion(
                    format!("unknown align `{other}`: expected start, center or end"),
                    other,
                    ["start", "center", "end"],
                ),
            );
            None
        }
    }
}

/// The keys of the long form of a hint list.
struct HintListOptions<'a> {
    kinds: &'a Node,
    list: Option<&'a Node>,
    max: Option<&'a Node>,
    locations: Option<&'a Node>,
    width: Option<&'a Node>,
}

/// The hint kinds of a list, each declared by the game.
fn hint_kinds(
    node: &Node,
    catalog: &HintCatalog,
    diagnostics: &mut Diagnostics,
) -> Option<Vec<Identifier>> {
    let mut kinds: Vec<Identifier> = Vec::new();
    for entry in read::list(node, diagnostics)? {
        let kind: Identifier = read::identifier(entry, diagnostics)?;
        if catalog.kind(&kind).is_none() {
            diagnostics.error(
                &entry.position,
                with_suggestion(
                    format!(
                        "unknown hint kind `{kind}`: declare it under `hint_kinds:` in game.yaml"
                    ),
                    kind.as_str(),
                    catalog.kinds.iter().map(|known| known.id.as_str()),
                ),
            );
            return None;
        }
        kinds.push(kind);
    }
    if kinds.is_empty() {
        diagnostics.error(
            &node.position,
            "a hint list needs at least one kind".to_string(),
        );
        return None;
    }
    Some(kinds)
}

/// `locations: [frogs-2, ...]`: one line per location, for a kind whose first
/// field is a location (Always hints).
fn fixed_locations(
    node: &Node,
    kind: &Identifier,
    catalog: &HintCatalog,
    diagnostics: &mut Diagnostics,
) -> Option<Vec<Identifier>> {
    let takes_location: bool = catalog
        .kind(kind)
        .is_some_and(|found| found.fields.first() == Some(&HintField::Location));
    if !takes_location {
        diagnostics.error(
            &node.position,
            format!("`locations` needs a hint kind whose first field is a location, not `{kind}`"),
        );
        return None;
    }
    let mut locations: Vec<Identifier> = Vec::new();
    for entry in read::list(node, diagnostics)? {
        let location: Identifier = read::identifier(entry, diagnostics)?;
        if !catalog.locations.iter().any(|named| named.id == location) {
            diagnostics.error(
                &entry.position,
                with_suggestion(
                    format!(
                        "unknown location `{location}`: declare it under `locations:` in game.yaml"
                    ),
                    location.as_str(),
                    catalog.locations.iter().map(|named| named.id.as_str()),
                ),
            );
            return None;
        }
        locations.push(location);
    }
    Some(locations)
}
