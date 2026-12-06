//! Builds the view tree the renderer draws, from the state and the layouts.
//!
//! Layer 3 of the Clean Architecture (docs/03-rules.md §2.3). The tree is fully
//! resolved: the renderer decides nothing, it only turns nodes into elements
//! (docs/06-architecture.md §4.2).

pub mod tree;

use crate::tree::{
    ActionName, ActionsView, Align, AnchorName, AssetRef, FontFace, HintKindView, HintRowView,
    ItemView, LayoutEntry, MarkView, PlaceView, PresetEntry, Region, SplitDirection, TextLook,
    ViewKind, ViewNode, ViewTree,
};
use tracker_application::session::Session;
use tracker_application::zoom::Zoom;
use tracker_domain::asset::{AssetPath, Image};
use tracker_domain::composition::{Arrangement, Direction};
use tracker_domain::hint::{Hint, HintCatalog, HintField, HintSlot, HintValue};
use tracker_domain::id::{Identifier, ItemId, LayoutId};
use tracker_domain::item::{ItemDefinition, ItemState, MarkValue, Progression};
use tracker_domain::layout::{
    Action, Align as LayoutAlign, Background, HintLines, HintsNode, ImageNode, ItemActions,
    ItemNode, Layout, LayoutBody, LayoutNode, LinkLabel, LinkNode, NoteNode, Place, PopupNode,
    SlotAdjustments, SlotArea, TextNode,
};
use tracker_domain::placement::{Anchor, Placement};
use tracker_domain::theme::{Font, Rendering, Style, Theme};
use tracker_domain::tracker::Tracker;

/// The font family name given to a pack font, unique per file.
fn font_family(file: &AssetPath) -> String {
    format!("pack-font:{file}")
}

/// How a row or a column aligns its children: as written, or `default`.
fn view_align(written: Option<LayoutAlign>, default: Align) -> Align {
    match written {
        Some(LayoutAlign::Start) => Align::Start,
        Some(LayoutAlign::Center) => Align::Center,
        Some(LayoutAlign::End) => Align::End,
        None => default,
    }
}

fn asset_ref(asset: &AssetPath) -> AssetRef {
    AssetRef {
        pack: asset.pack().as_str().to_string(),
        path: asset.path().to_string(),
        region: None,
    }
}

/// The file and cell of an image, for the renderer.
pub fn image_ref(image: &Image) -> AssetRef {
    let mut reference: AssetRef = asset_ref(&image.asset);
    reference.region = image.region.map(|region| Region {
        x: region.x,
        y: region.y,
        width: region.width,
        height: region.height,
    });
    reference
}

fn place_view(placement: Placement) -> PlaceView {
    PlaceView {
        anchor: match placement.anchor {
            Anchor::Center => AnchorName::Center,
            Anchor::Up => AnchorName::Up,
            Anchor::Down => AnchorName::Down,
            Anchor::Left => AnchorName::Left,
            Anchor::Right => AnchorName::Right,
            Anchor::UpLeft => AnchorName::UpLeft,
            Anchor::UpRight => AnchorName::UpRight,
            Anchor::DownLeft => AnchorName::DownLeft,
            Anchor::DownRight => AnchorName::DownRight,
        },
        x: placement.shift.x,
        y: placement.shift.y,
    }
}

/// `look` in the placement's font size, if it sets one.
fn sized(look: TextLook, placement: Placement) -> TextLook {
    TextLook {
        size: placement.font_size.unwrap_or(look.size),
        ..look
    }
}

fn action_name(action: Action) -> ActionName {
    match action {
        Action::Advance => ActionName::Advance,
        Action::Retreat => ActionName::Retreat,
        Action::CycleMark => ActionName::CycleMark,
        Action::CycleMarkBack => ActionName::CycleMarkBack,
        // `actions_view` asks the item first: the wheel is never left as is.
        Action::ScrollForward | Action::ScrollBack => ActionName::Nothing,
        Action::TogglePopup => ActionName::TogglePopup,
        Action::Nothing => ActionName::Nothing,
    }
}

/// What each input does on the item of `definition`, as the renderer sends it.
fn actions_view(actions: &ItemActions, definition: &ItemDefinition) -> ActionsView {
    let name = |action: Action| -> ActionName { action_name(action.on_item(definition)) };
    ActionsView {
        left_click: name(actions.left_click),
        right_click: name(actions.right_click),
        middle_click: name(actions.middle_click),
        wheel_up: name(actions.wheel_up),
        wheel_down: name(actions.wheel_down),
    }
}

/// The view of `layout` for the current state of `tracker`.
/// The view of the whole session: its zones and the layouts in them.
pub fn build_view(session: &Session) -> ViewTree {
    let composition = session.composition();
    let mut fonts: Vec<FontFace> = Vec::new();
    let root: ViewNode = match composition.visible_arrangement() {
        Some(arrangement) => arrangement_node(session, &arrangement, &mut Vec::new(), &mut fonts),
        None => ViewNode {
            key: "empty".to_string(),
            kind: ViewKind::Empty {
                message: "No layout on screen: open one from the Layouts menu.".to_string(),
            },
            children: Vec::new(),
        },
    };
    let background: String = composition
        .layouts()
        .first()
        .and_then(|layout| session.themed_layout(layout))
        .map_or_else(
            || Theme::standard().background.as_str().to_string(),
            |themed| themed.theme.background.as_str().to_string(),
        );
    let layouts: Vec<LayoutEntry> = session
        .library()
        .layouts()
        .iter()
        .map(|themed| LayoutEntry {
            id: themed.layout.id.to_string(),
            name: themed.layout.name.clone(),
            in_composition: composition.contains(&themed.layout.id),
            hidden: composition.is_hidden(&themed.layout.id),
        })
        .collect();
    ViewTree {
        root,
        background,
        fonts,
        arranging: session.is_arranging(),
        zoom: session.zoom().percent(),
        zooms: Zoom::ALL.into_iter().map(Zoom::percent).collect(),
        can_undo: session.can_undo(),
        can_redo: session.can_redo(),
        layouts,
        presets: session
            .library()
            .presets()
            .iter()
            .map(|preset| PresetEntry {
                id: preset.id.to_string(),
                name: preset.name.clone(),
            })
            .collect(),
    }
}

fn arrangement_node(
    session: &Session,
    arrangement: &Arrangement,
    path: &mut Vec<usize>,
    fonts: &mut Vec<FontFace>,
) -> ViewNode {
    let path_text: String = path
        .iter()
        .map(usize::to_string)
        .collect::<Vec<String>>()
        .join(".");
    match arrangement {
        Arrangement::Pane(layout) => pane_node(session, layout, fonts),
        Arrangement::Split(split) => {
            let mut children: Vec<ViewNode> = Vec::new();
            for (index, part) in split.parts.iter().enumerate() {
                path.push(index);
                children.push(arrangement_node(session, part, path, fonts));
                path.pop();
            }
            ViewNode {
                key: format!("split:{path_text}"),
                kind: ViewKind::Split {
                    direction: match split.direction {
                        Direction::Row => SplitDirection::Row,
                        Direction::Column => SplitDirection::Column,
                    },
                },
                children,
            }
        }
    }
}

fn pane_node(session: &Session, layout_id: &LayoutId, fonts: &mut Vec<FontFace>) -> ViewNode {
    let key: String = format!("pane:{layout_id}");
    let Some(themed) = session.themed_layout(layout_id) else {
        return ViewNode {
            key,
            kind: ViewKind::Empty {
                message: format!("The layout {layout_id} is not loaded."),
            },
            children: Vec::new(),
        };
    };
    let theme: &Theme = &themed.theme;
    for file in theme_fonts(theme) {
        let face: FontFace = FontFace {
            family: font_family(file),
            file: asset_ref(file),
        };
        if !fonts.contains(&face) {
            fonts.push(face);
        }
    }
    let content: ViewNode = build_layout(
        session.tracker(),
        &themed.layout,
        theme,
        session.open_popup(),
        &key,
    );
    ViewNode {
        key,
        kind: ViewKind::Pane {
            layout: layout_id.to_string(),
            name: themed.layout.name.clone(),
            background: theme.background.as_str().to_string(),
            pixelated: theme.rendering == Rendering::Pixelated,
        },
        children: vec![content],
    }
}

/// Every font file a theme uses: its font, the item fonts and the styles'.
fn theme_fonts(theme: &Theme) -> Vec<&AssetPath> {
    [&theme.font]
        .into_iter()
        .chain(theme.item_text.as_ref())
        .chain(theme.item_mark.as_ref())
        .filter_map(|font| font.file.as_ref())
        .chain(
            theme
                .styles
                .values()
                .filter_map(|style| style.font_file.as_ref()),
        )
        .collect()
}

/// How a hint value is written in the view and sent back by the editor.
/// The header of a column of hints.
fn field_label(field: HintField) -> &'static str {
    match field {
        HintField::Zone => "Zone",
        HintField::Goal => "Goal",
        HintField::Location => "Location",
        HintField::Item => "Item",
        HintField::Text => "Hint",
    }
}

/// Whether the field offers a list to choose from.
fn is_list_field(field: HintField) -> bool {
    match field {
        HintField::Zone | HintField::Goal | HintField::Location | HintField::Item => true,
        HintField::Text => false,
    }
}

fn hint_value_text(value: &HintValue) -> String {
    match value {
        HintValue::Entry(entry) => entry.to_string(),
        HintValue::Item(item) => item.to_string(),
        HintValue::Text(text) => text.clone(),
    }
}

/// The content of one layout, its keys starting with `key_prefix`.
/// `open_popup` is the trigger item of the popup open now, if any.
pub fn build_layout(
    tracker: &Tracker,
    layout: &Layout,
    theme: &Theme,
    open_popup: Option<&ItemId>,
    key_prefix: &str,
) -> ViewNode {
    let builder: Builder<'_> = Builder {
        tracker,
        theme,
        open_popup,
        slot: None,
    };
    let key: String = format!("{key_prefix}/layout");
    match &layout.body {
        LayoutBody::Flow {
            background: None,
            content,
        } => ViewNode {
            children: builder.children(content, &key),
            key,
            kind: ViewKind::Column {
                gap: theme.gap,
                align: Align::Start,
            },
        },
        // Rows and grids start from the top left corner of the image.
        LayoutBody::Flow {
            background: Some(background),
            content,
        } => {
            let whole: SlotArea = SlotArea {
                x: background.crop.left,
                y: background.crop.top,
                width: background.visible_width(),
                height: background.visible_height(),
            };
            let column: ViewNode = ViewNode {
                key: format!("{key}.content"),
                kind: ViewKind::Column {
                    gap: theme.gap,
                    align: Align::Start,
                },
                children: builder.children(content, &key),
            };
            board(background, vec![slot_node(background, &whole, column)], key)
        }
        LayoutBody::Placed { background, places } => {
            let slots: Vec<ViewNode> = places
                .iter()
                .filter_map(|place| builder.place(place, background, &key))
                .collect();
            board(background, slots, key)
        }
    }
}

fn board(background: &Background, slots: Vec<ViewNode>, key: String) -> ViewNode {
    ViewNode {
        key,
        kind: ViewKind::Board {
            image: image_ref(&background.image),
            width: background.visible_width(),
            height: background.visible_height(),
            image_width: background.width,
            image_height: background.height,
            crop_left: background.crop.left,
            crop_top: background.crop.top,
        },
        children: slots,
    }
}

/// A slot, its place counted from the visible corner of the background:
/// slots keep the coordinates of the whole image (docs/05 §6.6).
fn slot_node(background: &Background, area: &SlotArea, child: ViewNode) -> ViewNode {
    ViewNode {
        key: format!("{}.slot", child.key),
        kind: ViewKind::Slot {
            x: area.x.saturating_sub(background.crop.left),
            y: area.y.saturating_sub(background.crop.top),
            width: area.width,
            height: area.height,
        },
        children: vec![child],
    }
}

struct Builder<'a> {
    tracker: &'a Tracker,
    theme: &'a Theme,
    open_popup: Option<&'a ItemId>,
    /// Inside a slot, items take its size and its adjustments
    /// (docs/05-format-packs.md §6.6).
    slot: Option<InSlot<'a>>,
}

#[derive(Clone, Copy)]
struct InSlot<'a> {
    size: u32,
    adjustments: &'a SlotAdjustments,
}

impl Builder<'_> {
    /// What a slot holds, placed in it; nothing when it is hidden.
    fn place(&self, place: &Place, background: &Background, parent_key: &str) -> Option<ViewNode> {
        let in_slot: Builder<'_> = Builder {
            tracker: self.tracker,
            theme: self.theme,
            open_popup: self.open_popup,
            slot: Some(InSlot {
                size: place.area.width.min(place.area.height),
                adjustments: &place.adjustments,
            }),
        };
        let child: ViewNode = in_slot.node(&place.node, &format!("{parent_key}.{}", place.slot))?;
        Some(slot_node(background, &place.area, child))
    }

    fn children(&self, nodes: &[LayoutNode], parent_key: &str) -> Vec<ViewNode> {
        nodes
            .iter()
            .enumerate()
            .filter_map(|(index, node)| self.node(node, &format!("{parent_key}.{index}")))
            .collect()
    }

    fn node(&self, node: &LayoutNode, key: &str) -> Option<ViewNode> {
        let (kind, children): (ViewKind, Vec<ViewNode>) = match node {
            LayoutNode::Row(container) => (
                ViewKind::Row {
                    gap: container.gap.unwrap_or(self.theme.gap),
                    align: view_align(container.align, Align::Center),
                },
                self.children(&container.children, key),
            ),
            LayoutNode::Column(container) => (
                ViewKind::Column {
                    gap: container.gap.unwrap_or(self.theme.gap),
                    align: view_align(container.align, Align::Start),
                },
                self.children(&container.children, key),
            ),
            LayoutNode::Grid(grid) => (
                ViewKind::Grid {
                    columns: grid.columns(),
                    item_size: self.theme.item_size,
                    gap: grid.gap.unwrap_or(self.theme.gap),
                },
                self.children(&grid.children, key),
            ),
            LayoutNode::Item(item) => (ViewKind::Item(Box::new(self.item(item)?)), Vec::new()),
            LayoutNode::Text(text) => (self.text(text), Vec::new()),
            LayoutNode::Spacer(size) => (ViewKind::Spacer { size: *size }, Vec::new()),
            LayoutNode::Image(image) => (self.image(image), Vec::new()),
            LayoutNode::Link(link) => (self.link(link), Vec::new()),
            LayoutNode::Note(note) => (self.note(note), Vec::new()),
            LayoutNode::Popup(popup) => return self.popup(popup, key),
            LayoutNode::Hints(hints) => (self.hints(hints), Vec::new()),
            // A hidden node is left out; a shown one keeps its own key.
            LayoutNode::When(condition, inner) => {
                return if condition.holds(self.tracker) {
                    self.node(inner, key)
                } else {
                    None
                };
            }
        };
        Some(ViewNode {
            key: key.to_string(),
            kind,
            children,
        })
    }

    fn style(&self, name: Option<&Identifier>) -> Option<&Style> {
        name.and_then(|style| self.theme.style(style))
    }

    /// The theme font, with the size and color of `style` if it sets them.
    fn text_look(&self, style: Option<&Style>, color: Option<String>) -> TextLook {
        self.look_of(&self.theme.font, style, color)
    }

    /// `font`, overridden by `style`, then by `color`.
    fn look_of(&self, font: &Font, style: Option<&Style>, color: Option<String>) -> TextLook {
        TextLook {
            family: style
                .and_then(|found| found.font_file.as_ref())
                .or(font.file.as_ref())
                .map(font_family),
            size: style.and_then(|found| found.font_size).unwrap_or(font.size),
            color: color
                .or_else(|| {
                    style
                        .and_then(|found| found.color.as_ref())
                        .map(|found| found.as_str().to_string())
                })
                .unwrap_or_else(|| font.color.as_str().to_string()),
        }
    }

    fn image(&self, node: &ImageNode) -> ViewKind {
        ViewKind::Image {
            image: image_ref(&node.image),
            size: node.size.unwrap_or(self.theme.item_size),
        }
    }

    fn link(&self, node: &LinkNode) -> ViewKind {
        let (text, image): (Option<String>, Option<AssetRef>) = match &node.label {
            LinkLabel::Text(text) => (Some(text.clone()), None),
            LinkLabel::Image(image) => (None, Some(image_ref(image))),
        };
        ViewKind::Link {
            url: node.url.clone(),
            text,
            image,
            size: self.theme.item_size,
            look: self.text_look(None, None),
        }
    }

    fn note(&self, node: &NoteNode) -> ViewKind {
        ViewKind::Note {
            note: node.note.as_str().to_string(),
            text: self.tracker.note(&node.note).to_string(),
            lines: node.lines,
            width: node.width,
            look: self.text_look(None, None),
        }
    }

    /// Every line of a hint list, written or not.
    fn hints(&self, node: &HintsNode) -> ViewKind {
        let catalog: Option<&HintCatalog> = self.tracker.hint_catalog(&node.game);
        let kinds: Vec<HintKindView> = node
            .kinds
            .iter()
            .map(|kind| HintKindView {
                id: kind.to_string(),
                name: catalog
                    .and_then(|found| found.kind(kind))
                    .map_or_else(|| kind.to_string(), |found| found.name.clone()),
            })
            .collect();
        let rows: Vec<HintRowView> = (0..node.lines.count())
            .map(|index| {
                let fixed_location: Option<&Identifier> = match &node.lines {
                    HintLines::Locations(locations) => {
                        usize::try_from(index).ok().and_then(|at| locations.get(at))
                    }
                    HintLines::Free(_) => None,
                };
                let slot: HintSlot = HintSlot {
                    list: node.list.clone(),
                    index,
                };
                self.hint_row(
                    index,
                    self.tracker.hint(&slot),
                    fixed_location,
                    node.kinds.first(),
                    catalog,
                )
            })
            .collect();
        let columns: Vec<String> = node
            .kinds
            .first()
            .and_then(|first| catalog.and_then(|found| found.kind(first)))
            .map(|kind| {
                kind.fields
                    .iter()
                    .map(|field| field_label(*field).to_string())
                    .collect()
            })
            .unwrap_or_default();
        ViewKind::Hints {
            list: node.list.to_string(),
            game: node.game.to_string(),
            kinds,
            columns,
            rows,
            width: node.width,
            look: self.text_look(None, None),
        }
    }

    fn hint_row(
        &self,
        index: u32,
        hint: Option<&Hint>,
        fixed_location: Option<&Identifier>,
        first_kind: Option<&Identifier>,
        catalog: Option<&HintCatalog>,
    ) -> HintRowView {
        let fixed_name: Option<String> = fixed_location.map(|location| {
            catalog
                .and_then(|found| found.locations.iter().find(|named| &named.id == location))
                .map_or_else(|| location.to_string(), |named| named.name.clone())
        });
        let Some(hint) = hint else {
            let field_count: usize = first_kind
                .and_then(|kind| catalog.and_then(|found| found.kind(kind)))
                .map_or(0, |kind| kind.fields.len());
            let mut cells: Vec<String> = vec![String::new(); field_count];
            if let (Some(first), Some(name)) = (cells.first_mut(), fixed_name.as_ref()) {
                first.clone_from(name);
            }
            return HintRowView {
                index,
                kind: None,
                summary: fixed_name
                    .map(|name| format!("{name}: ?"))
                    .unwrap_or_default(),
                note: String::new(),
                done: false,
                fixed_location: fixed_location.map(ToString::to_string),
                values: Vec::new(),
                custom: vec![false; cells.len()],
                cells,
            };
        };
        let fields: &[HintField] = catalog
            .and_then(|found| found.kind(&hint.kind))
            .map_or(&[], |kind| kind.fields.as_slice());
        HintRowView {
            index,
            kind: Some(hint.kind.to_string()),
            summary: self.hint_summary(hint, fields, catalog),
            note: hint.note.clone(),
            done: hint.done,
            fixed_location: fixed_location.map(ToString::to_string),
            values: hint
                .values
                .iter()
                .map(|value| value.as_ref().map(hint_value_text))
                .collect(),
            cells: fields
                .iter()
                .enumerate()
                .map(|(at, field)| {
                    hint.values
                        .get(at)
                        .and_then(Option::as_ref)
                        .map(|written| self.hint_value_name(*field, written, catalog))
                        .unwrap_or_default()
                })
                .collect(),
            custom: fields
                .iter()
                .enumerate()
                .map(|(at, field)| {
                    let free: bool = matches!(hint.values.get(at), Some(Some(HintValue::Text(_))));
                    free && is_list_field(*field)
                })
                .collect(),
        }
    }

    /// The values of a hint in a few words: a location and its item read
    /// "Frogs 2: Hookshot", other values are joined by " · ".
    fn hint_summary(
        &self,
        hint: &Hint,
        fields: &[HintField],
        catalog: Option<&HintCatalog>,
    ) -> String {
        let names: Vec<(HintField, String)> = fields
            .iter()
            .zip(&hint.values)
            .filter_map(|(field, value)| {
                value
                    .as_ref()
                    .map(|written| (*field, self.hint_value_name(*field, written, catalog)))
            })
            .collect();
        let mut parts: Vec<String> = Vec::new();
        let mut index: usize = 0;
        while let Some((field, name)) = names.get(index) {
            match (field, names.get(index + 1)) {
                (HintField::Location, Some((HintField::Item, item))) => {
                    parts.push(format!("{name}: {item}"));
                    index += 2;
                }
                (HintField::Location, None) => {
                    parts.push(format!("{name}: ?"));
                    index += 1;
                }
                (
                    HintField::Zone
                    | HintField::Goal
                    | HintField::Location
                    | HintField::Item
                    | HintField::Text,
                    _,
                ) => {
                    parts.push(name.clone());
                    index += 1;
                }
            }
        }
        parts.join(" · ")
    }

    fn hint_value_name(
        &self,
        field: HintField,
        value: &HintValue,
        catalog: Option<&HintCatalog>,
    ) -> String {
        match value {
            HintValue::Entry(entry) => catalog
                .and_then(|found| found.choices(field).iter().find(|named| &named.id == entry))
                .map_or_else(|| entry.to_string(), |named| named.name.clone()),
            HintValue::Item(item) => self.tracker.definition(item).map_or_else(
                || item.to_string(),
                |definition| definition.name().to_string(),
            ),
            HintValue::Text(text) => text.clone(),
        }
    }

    /// The trigger first, then the content while the popup is open.
    fn popup(&self, node: &PopupNode, key: &str) -> Option<ViewNode> {
        let open: bool = self.open_popup == Some(&node.trigger.item);
        let trigger: ViewNode = ViewNode {
            key: format!("{key}.trigger"),
            kind: ViewKind::Item(Box::new(self.item(&node.trigger)?)),
            children: Vec::new(),
        };
        let mut children: Vec<ViewNode> = vec![trigger];
        if open {
            children.push(ViewNode {
                key: format!("{key}.content"),
                kind: ViewKind::Column {
                    gap: self.theme.gap,
                    align: Align::Start,
                },
                children: self.children(&node.content, key),
            });
        }
        Some(ViewNode {
            key: key.to_string(),
            kind: ViewKind::Popup { open },
            children,
        })
    }

    fn text(&self, node: &TextNode) -> ViewKind {
        let style: Option<&Style> = self.style(node.style.as_ref());
        ViewKind::Text {
            text: node.text.clone(),
            look: self.text_look(style, None),
        }
    }

    /// The current value of every mark, each at its place.
    fn marks(
        &self,
        definition: &ItemDefinition,
        state: &ItemState,
        style: Option<&Style>,
    ) -> Vec<MarkView> {
        let look: TextLook = match &self.theme.item_mark {
            Some(font) => self.look_of(font, style, None),
            None => self.text_look(style, Some(self.theme.mark_color.as_str().to_string())),
        };
        definition
            .marks()
            .iter()
            .enumerate()
            .filter_map(|(index, mark)| {
                let value: &MarkValue = definition.mark_value(state, index)?;
                let place: Placement = match self
                    .slot
                    .and_then(|slot| slot.adjustments.for_mark(mark.name()))
                {
                    Some(adjustment) => mark.show().adjusted(adjustment),
                    None => mark.show(),
                };
                Some(MarkView {
                    label: Some(value.label.clone()).filter(|label| !label.is_empty()),
                    image: value.image.as_ref().map(image_ref),
                    look: sized(look.clone(), place),
                    place: place_view(place),
                })
            })
            .collect()
    }

    /// How an item looks: its current image, its text, dimmed if missing.
    fn item(&self, node: &ItemNode) -> Option<ItemView> {
        let id = &node.item;
        let style: Option<&Style> = self.style(node.style.as_ref());
        let definition: &ItemDefinition = self.tracker.definition(id)?;
        let state: ItemState = self.tracker.state(id)?;
        let obtained: bool = definition.is_obtained(&state);
        let at_max: bool = state.progress == definition.highest_progress(&state);
        let (name, image, text): (String, &Image, Option<String>) = match definition.progression() {
            Progression::Toggle => (definition.name().to_string(), definition.image(), None),
            Progression::Steps(steps) => match definition.current_step(&state) {
                Some(step) => (step.name.clone(), &step.image, step.text.clone()),
                // Not obtained: the first step, dimmed, without its text.
                None => match steps.as_slice().first() {
                    Some(first) => (first.name.clone(), &first.image, None),
                    None => (definition.name().to_string(), definition.image(), None),
                },
            },
            Progression::Counter(_) => {
                let text: Option<String> = obtained.then(|| state.progress.to_string());
                (definition.name().to_string(), definition.image(), text)
            }
        };
        let max_color: Option<String> =
            (at_max && obtained).then(|| self.theme.max_color.as_str().to_string());
        let text_place: Placement = match self.slot.and_then(|slot| slot.adjustments.text) {
            Some(adjustment) => definition.text_placement().adjusted(&adjustment),
            None => definition.text_placement(),
        };
        let text_font: &Font = self.theme.item_text.as_ref().unwrap_or(&self.theme.font);
        Some(ItemView {
            item: id.to_string(),
            name,
            image: image_ref(image),
            text,
            text_look: sized(self.look_of(text_font, style, max_color), text_place),
            text_place: place_view(text_place),
            marks: self.marks(definition, &state, style),
            glow: style
                .and_then(|found| found.glow.as_ref())
                .filter(|_| obtained)
                .map(image_ref),
            actions: actions_view(&node.actions, definition),
            size: self
                .slot
                .map(|slot| slot.size)
                .or_else(|| style.and_then(|found| found.size))
                .unwrap_or(self.theme.item_size),
            opacity: if obtained {
                1.0
            } else {
                self.theme.missing_opacity
            },
            grayscale: !obtained && self.theme.missing_grayscale,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracker_application::library::{Library, ThemedLayout};
    use tracker_domain::asset::AssetPath;
    use tracker_domain::composition::Composition;
    use tracker_domain::game::Game;
    use tracker_domain::hint::{HintKind, Named};
    use tracker_domain::id::{GameId, ItemId, LayoutId, PackId};
    use tracker_domain::item::{Counter, Step, Steps};
    use tracker_domain::layout::{Condition, Container, Crop};
    use tracker_domain::placement::{Adjustment, Shift};
    use tracker_domain::tracker::Command;

    fn identifier(text: &str) -> Identifier {
        Identifier::parse(text).unwrap()
    }

    fn pack() -> PackId {
        PackId::new(identifier("oot-test"))
    }

    fn item_id(name: &str) -> ItemId {
        ItemId::new(GameId::new(identifier("oot")), identifier(name))
    }

    fn image(name: &str) -> Image {
        Image::whole(AssetPath::new(
            pack(),
            format!("games/oot/images/{name}.png"),
        ))
    }

    fn tracker() -> Tracker {
        let bomb_bag = Steps::new(
            ["20", "30", "40"]
                .iter()
                .map(|text| Step {
                    name: "Bomb Bag".to_string(),
                    image: image("bomb-bag"),
                    text: Some(text.to_string()),
                })
                .collect(),
        )
        .unwrap();
        Tracker::new(vec![Game {
            id: GameId::new(identifier("oot")),
            name: "Ocarina of Time".to_string(),
            hints: HintCatalog::empty(),
            items: vec![
                ItemDefinition::new(
                    item_id("bow"),
                    "Bow".to_string(),
                    image("bow"),
                    Progression::Toggle,
                ),
                ItemDefinition::new(
                    item_id("bomb-bag"),
                    "Bomb Bag".to_string(),
                    image("bomb-bag"),
                    Progression::Steps(bomb_bag),
                ),
                ItemDefinition::new(
                    item_id("gold-skulltula"),
                    "Gold Skulltula Token".to_string(),
                    image("gold-skulltula"),
                    Progression::Counter(Counter::with_bounds(0, 3, 1).unwrap()),
                ),
            ],
        }])
        .unwrap()
    }

    fn item_node(name: &str) -> LayoutNode {
        LayoutNode::Item(ItemNode {
            item: item_id(name),
            style: None,
            actions: ItemActions::standard(),
        })
    }

    fn layout() -> Layout {
        Layout {
            id: LayoutId::new(pack(), identifier("compact")),
            name: "Compact".to_string(),
            theme: None,
            body: flow(vec![LayoutNode::Row(Container {
                gap: Some(8),
                align: None,
                children: vec![
                    item_node("bow"),
                    item_node("bomb-bag"),
                    item_node("gold-skulltula"),
                ],
            })]),
        }
    }

    fn flow(content: Vec<LayoutNode>) -> LayoutBody {
        LayoutBody::Flow {
            background: None,
            content,
        }
    }

    fn items(tree: &ViewNode) -> Vec<ItemView> {
        tree.children[0]
            .children
            .iter()
            .filter_map(|node| match &node.kind {
                ViewKind::Item(item) => Some(item.as_ref().clone()),
                ViewKind::Row { .. }
                | ViewKind::Column { .. }
                | ViewKind::Grid { .. }
                | ViewKind::Text { .. }
                | ViewKind::Spacer { .. }
                | ViewKind::Image { .. }
                | ViewKind::Link { .. }
                | ViewKind::Note { .. }
                | ViewKind::Popup { .. }
                | ViewKind::Split { .. }
                | ViewKind::Pane { .. }
                | ViewKind::Empty { .. }
                | ViewKind::Board { .. }
                | ViewKind::Slot { .. }
                | ViewKind::Hints { .. } => None,
            })
            .collect()
    }

    #[test]
    fn missing_items_are_dimmed_and_gray() {
        let tree = build_layout(&tracker(), &layout(), &Theme::standard(), None, "pane");

        let bow = &items(&tree)[0];

        assert_eq!(bow.opacity, 0.5);
        assert!(bow.grayscale);
    }

    #[test]
    fn obtained_items_are_fully_visible() {
        let mut tracker = tracker();
        tracker.apply(Command::Advance(item_id("bow"))).unwrap();

        let tree = build_layout(&tracker, &layout(), &Theme::standard(), None, "pane");

        let bow = &items(&tree)[0];
        assert_eq!(bow.opacity, 1.0);
        assert!(!bow.grayscale);
    }

    #[test]
    fn steps_show_their_text_and_turn_green_at_the_last_step() {
        let mut tracker = tracker();
        tracker
            .apply(Command::Retreat(item_id("bomb-bag")))
            .unwrap();

        let tree = build_layout(&tracker, &layout(), &Theme::standard(), None, "pane");

        let bomb_bag = &items(&tree)[1];
        assert_eq!(bomb_bag.text.as_deref(), Some("40"));
        assert_eq!(
            bomb_bag.text_look.color,
            Theme::standard().max_color.as_str()
        );
    }

    #[test]
    fn a_missing_steps_item_shows_its_first_step_without_text() {
        let tree = build_layout(&tracker(), &layout(), &Theme::standard(), None, "pane");

        let bomb_bag = &items(&tree)[1];

        assert_eq!(bomb_bag.text, None);
    }

    #[test]
    fn counters_show_their_value_once_above_the_minimum() {
        let mut tracker = tracker();
        tracker
            .apply(Command::Advance(item_id("gold-skulltula")))
            .unwrap();

        let tree = build_layout(&tracker, &layout(), &Theme::standard(), None, "pane");

        assert_eq!(items(&tree)[2].text.as_deref(), Some("1"));
    }

    #[test]
    fn a_style_changes_the_size_of_one_item() {
        let mut theme = Theme::standard();
        let big = identifier("big");
        theme.styles.insert(
            big.clone(),
            Style {
                size: Some(48),
                color: None,
                font_size: None,
                font_file: None,
                glow: None,
            },
        );
        let mut layout = layout();
        layout.body = flow(vec![LayoutNode::Item(ItemNode {
            item: item_id("bow"),
            style: Some(big),
            actions: ItemActions::standard(),
        })]);

        let tree = build_layout(&tracker(), &layout, &theme, None, "pane");

        let ViewKind::Item(bow) = &tree.children[0].kind else {
            panic!("expected an item");
        };
        assert_eq!(bow.size, 48);
    }

    #[test]
    fn placed_items_take_the_size_of_their_slot() {
        let mut layout = layout();
        layout.body = LayoutBody::Placed {
            background: Background {
                image: image("board"),
                width: 200,
                height: 100,
                crop: Crop::NONE,
            },
            places: vec![Place {
                slot: identifier("bow"),
                area: SlotArea {
                    x: 10,
                    y: 20,
                    width: 40,
                    height: 30,
                },
                node: item_node("bow"),
                adjustments: SlotAdjustments {
                    text: Some(Adjustment {
                        shift: Shift { x: 0, y: -3 },
                        font_size: Some(16),
                    }),
                    marks: Vec::new(),
                },
            }],
        };

        let tree = build_layout(&tracker(), &layout, &Theme::standard(), None, "pane");

        assert!(matches!(tree.kind, ViewKind::Board { width: 200, .. }));
        let slot = &tree.children[0];
        assert!(matches!(slot.kind, ViewKind::Slot { x: 10, y: 20, .. }));
        let ViewKind::Item(bow) = &slot.children[0].kind else {
            panic!("the slot holds the bow");
        };
        assert_eq!(bow.size, 30);
        assert_eq!(bow.text_place.anchor, AnchorName::DownRight);
        assert_eq!(bow.text_place.y, -3);
        assert_eq!(bow.text_look.size, 16);
    }

    #[test]
    fn a_node_is_shown_only_while_its_condition_holds() {
        let mut tracker = tracker();
        let mut layout = layout();
        layout.body = flow(vec![LayoutNode::When(
            Box::new(Condition::Item {
                item: item_id("bow"),
                at_least: None,
            }),
            Box::new(item_node("bomb-bag")),
        )]);

        let hidden = build_layout(&tracker, &layout, &Theme::standard(), None, "pane");
        tracker.apply(Command::Advance(item_id("bow"))).unwrap();
        let shown = build_layout(&tracker, &layout, &Theme::standard(), None, "pane");

        assert!(hidden.children.is_empty());
        assert_eq!(shown.children.len(), 1);
    }

    #[test]
    fn a_session_with_two_layouts_shows_two_panes_in_a_split() {
        let themed = |name: &str| ThemedLayout {
            layout: Layout {
                id: LayoutId::new(pack(), identifier(name)),
                ..layout()
            },
            theme: Theme::standard(),
        };
        let library = Library::new(
            vec![Game {
                id: GameId::new(identifier("oot")),
                name: "Ocarina of Time".to_string(),
                items: Vec::new(),
                hints: HintCatalog::empty(),
            }],
            vec![themed("compact"), themed("notes")],
            Vec::new(),
        );
        let mut composition = Composition::empty();
        composition.add(LayoutId::new(pack(), identifier("compact")));
        composition.add(LayoutId::new(pack(), identifier("notes")));
        let session = Session::open(library, composition).unwrap();

        let tree = build_view(&session);

        let ViewKind::Split { direction } = &tree.root.kind else {
            panic!("two layouts make a split");
        };
        assert_eq!(*direction, SplitDirection::Row);
        assert_eq!(tree.root.children.len(), 2);
        assert!(matches!(tree.root.children[1].kind, ViewKind::Pane { .. }));
        assert_eq!(tree.layouts.len(), 2);
    }

    #[test]
    fn keys_follow_the_position_in_the_layout() {
        let tree = build_layout(&tracker(), &layout(), &Theme::standard(), None, "pane");

        let row = &tree.children[0];

        assert_eq!(row.key, "pane/layout.0");
        assert_eq!(row.children[1].key, "pane/layout.0.1");
        assert_eq!(
            row.kind,
            ViewKind::Row {
                gap: 8,
                align: Align::Center
            }
        );
    }

    #[test]
    fn item_views_carry_the_item_id_for_inputs() {
        let tree = build_layout(&tracker(), &layout(), &Theme::standard(), None, "pane");

        assert_eq!(items(&tree)[0].item, "oot/bow");
    }

    fn tracker_with_hints() -> Tracker {
        let catalog = HintCatalog {
            kinds: vec![HintKind {
                id: identifier("always"),
                name: "Always".to_string(),
                fields: vec![HintField::Location, HintField::Item],
            }],
            zones: Vec::new(),
            goals: Vec::new(),
            locations: vec![Named {
                id: identifier("frogs-2"),
                name: "Frogs 2".to_string(),
            }],
        };
        Tracker::new(vec![Game {
            id: GameId::new(identifier("oot")),
            name: "Ocarina of Time".to_string(),
            hints: catalog,
            items: vec![ItemDefinition::new(
                item_id("bow"),
                "Bow".to_string(),
                image("bow"),
                Progression::Toggle,
            )],
        }])
        .unwrap()
    }

    fn always_hints() -> HintsNode {
        HintsNode {
            list: identifier("always"),
            game: GameId::new(identifier("oot")),
            kinds: vec![identifier("always")],
            lines: HintLines::Locations(vec![identifier("frogs-2")]),
            width: 300,
        }
    }

    fn hints_view(tracker: &Tracker) -> ViewKind {
        let layout = Layout {
            id: LayoutId::new(pack(), identifier("hints")),
            name: "Hints".to_string(),
            theme: None,
            body: flow(vec![LayoutNode::Hints(always_hints())]),
        };
        let tree = build_layout(tracker, &layout, &Theme::standard(), None, "pane");
        tree.children[0].kind.clone()
    }

    #[test]
    fn a_hint_list_is_a_table_with_one_column_per_field() {
        let ViewKind::Hints { columns, rows, .. } = hints_view(&tracker_with_hints()) else {
            panic!("a hint list");
        };

        assert_eq!(columns, vec!["Location", "Item"]);
        assert_eq!(rows[0].cells, vec!["Frogs 2".to_string(), String::new()]);
    }

    #[test]
    fn each_cell_shows_the_name_of_its_value() {
        let mut tracker = tracker_with_hints();
        tracker
            .apply(Command::SetHint {
                slot: HintSlot {
                    list: identifier("always"),
                    index: 0,
                },
                hint: Hint {
                    game: GameId::new(identifier("oot")),
                    kind: identifier("always"),
                    values: vec![
                        Some(HintValue::Entry(identifier("frogs-2"))),
                        Some(HintValue::Item(item_id("bow"))),
                    ],
                    note: String::new(),
                    done: false,
                },
            })
            .unwrap();

        let ViewKind::Hints { rows, .. } = hints_view(&tracker) else {
            panic!("a hint list");
        };

        assert_eq!(
            rows[0].cells,
            vec!["Frogs 2".to_string(), "Bow".to_string()]
        );
    }
}
