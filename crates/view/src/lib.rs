//! Builds the view tree the renderer draws, from the state and the layouts.
//!
//! Layer 3 of the Clean Architecture (docs/03-rules.md §2.3). The tree is fully
//! resolved: the renderer decides nothing, it only turns nodes into elements
//! (docs/06-architecture.md §4.2).

pub mod tree;

use crate::tree::{
    ActionName, ActionsView, AssetRef, FontFace, ItemView, Region, TextLook, ViewKind, ViewNode,
    ViewTree,
};
use tracker_domain::asset::{AssetPath, Image};
use tracker_domain::id::{Identifier, ItemId};
use tracker_domain::item::{ItemDefinition, ItemState, Progression};
use tracker_domain::layout::{
    Action, GridColumns, ImageNode, ItemActions, ItemNode, Layout, LayoutNode, LinkLabel, LinkNode,
    NoteNode, PopupNode, Resize, TextNode,
};
use tracker_domain::theme::{Rendering, Style, Theme};
use tracker_domain::tracker::Tracker;

/// The font family name given to a pack font, unique per file.
fn font_family(file: &AssetPath) -> String {
    format!("pack-font:{file}")
}

fn asset_ref(asset: &AssetPath) -> AssetRef {
    AssetRef {
        pack: asset.pack().as_str().to_string(),
        path: asset.path().to_string(),
        region: None,
    }
}

fn image_ref(image: &Image) -> AssetRef {
    let mut reference: AssetRef = asset_ref(&image.asset);
    reference.region = image.region.map(|region| Region {
        x: region.x,
        y: region.y,
        width: region.width,
        height: region.height,
    });
    reference
}

fn action_name(action: Action) -> ActionName {
    match action {
        Action::Advance => ActionName::Advance,
        Action::Retreat => ActionName::Retreat,
        Action::CycleMark => ActionName::CycleMark,
        Action::TogglePopup => ActionName::TogglePopup,
        Action::Nothing => ActionName::Nothing,
    }
}

fn actions_view(actions: &ItemActions) -> ActionsView {
    ActionsView {
        left_click: action_name(actions.left_click),
        right_click: action_name(actions.right_click),
        middle_click: action_name(actions.middle_click),
        wheel_up: action_name(actions.wheel_up),
        wheel_down: action_name(actions.wheel_down),
    }
}

/// The view of `layout` for the current state of `tracker`.
/// `open_popup` is the trigger item of the popup open now, if any.
pub fn build_view(
    tracker: &Tracker,
    layout: &Layout,
    theme: &Theme,
    open_popup: Option<&ItemId>,
) -> ViewTree {
    let builder: Builder<'_> = Builder {
        tracker,
        theme,
        open_popup,
    };
    let children: Vec<ViewNode> = builder.children(&layout.content, "layout");
    let fonts: Vec<FontFace> = theme
        .font
        .file
        .iter()
        .map(|file| FontFace {
            family: font_family(file),
            file: asset_ref(file),
        })
        .collect();
    ViewTree {
        root: ViewNode {
            key: "layout".to_string(),
            kind: ViewKind::Column { gap: theme.gap },
            children,
        },
        background: theme.background.as_str().to_string(),
        pixelated: theme.rendering == Rendering::Pixelated,
        scale_to_window: layout.resize == Resize::Scale,
        fonts,
    }
}

struct Builder<'a> {
    tracker: &'a Tracker,
    theme: &'a Theme,
    open_popup: Option<&'a ItemId>,
}

impl Builder<'_> {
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
                },
                self.children(&container.children, key),
            ),
            LayoutNode::Column(container) => (
                ViewKind::Column {
                    gap: container.gap.unwrap_or(self.theme.gap),
                },
                self.children(&container.children, key),
            ),
            LayoutNode::Grid(grid) => (
                ViewKind::Grid {
                    columns: match grid.columns() {
                        GridColumns::Fixed(count) => Some(count),
                        GridColumns::Automatic => None,
                    },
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
        TextLook {
            family: self.theme.font.file.as_ref().map(font_family),
            size: style
                .and_then(|found| found.font_size)
                .unwrap_or(self.theme.font.size),
            color: color
                .or_else(|| {
                    style
                        .and_then(|found| found.color.as_ref())
                        .map(|found| found.as_str().to_string())
                })
                .unwrap_or_else(|| self.theme.font.color.as_str().to_string()),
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
            look: self.text_look(None, None),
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
        let mark: Option<String> = state
            .marks
            .first()
            .filter(|value| **value > 0)
            .and_then(|_| definition.mark_value(&state, 0))
            .map(|value| value.label.clone());
        Some(ItemView {
            item: id.to_string(),
            name,
            image: image_ref(image),
            text,
            text_look: self.text_look(style, max_color),
            mark,
            mark_look: self.text_look(style, Some(self.theme.mark_color.as_str().to_string())),
            actions: actions_view(&node.actions),
            size: style
                .and_then(|found| found.size)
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
    use tracker_domain::asset::AssetPath;
    use tracker_domain::game::Game;
    use tracker_domain::id::{GameId, ItemId, LayoutId, PackId};
    use tracker_domain::item::{Counter, Step, Steps};
    use tracker_domain::layout::{Condition, Container};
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
            resize: Resize::Scale,
            content: vec![LayoutNode::Row(Container {
                gap: Some(8),
                children: vec![
                    item_node("bow"),
                    item_node("bomb-bag"),
                    item_node("gold-skulltula"),
                ],
            })],
        }
    }

    fn items(tree: &ViewTree) -> Vec<ItemView> {
        tree.root.children[0]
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
                | ViewKind::Popup { .. } => None,
            })
            .collect()
    }

    #[test]
    fn missing_items_are_dimmed_and_gray() {
        let tree = build_view(&tracker(), &layout(), &Theme::standard(), None);

        let bow = &items(&tree)[0];

        assert_eq!(bow.opacity, 0.5);
        assert!(bow.grayscale);
    }

    #[test]
    fn obtained_items_are_fully_visible() {
        let mut tracker = tracker();
        tracker.apply(Command::Advance(item_id("bow"))).unwrap();

        let tree = build_view(&tracker, &layout(), &Theme::standard(), None);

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

        let tree = build_view(&tracker, &layout(), &Theme::standard(), None);

        let bomb_bag = &items(&tree)[1];
        assert_eq!(bomb_bag.text.as_deref(), Some("40"));
        assert_eq!(
            bomb_bag.text_look.color,
            Theme::standard().max_color.as_str()
        );
    }

    #[test]
    fn a_missing_steps_item_shows_its_first_step_without_text() {
        let tree = build_view(&tracker(), &layout(), &Theme::standard(), None);

        let bomb_bag = &items(&tree)[1];

        assert_eq!(bomb_bag.text, None);
    }

    #[test]
    fn counters_show_their_value_once_above_the_minimum() {
        let mut tracker = tracker();
        tracker
            .apply(Command::Advance(item_id("gold-skulltula")))
            .unwrap();

        let tree = build_view(&tracker, &layout(), &Theme::standard(), None);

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
            },
        );
        let mut layout = layout();
        layout.content = vec![LayoutNode::Item(ItemNode {
            item: item_id("bow"),
            style: Some(big),
            actions: ItemActions::standard(),
        })];

        let tree = build_view(&tracker(), &layout, &theme, None);

        let ViewKind::Item(bow) = &tree.root.children[0].kind else {
            panic!("expected an item");
        };
        assert_eq!(bow.size, 48);
    }

    #[test]
    fn a_node_is_shown_only_while_its_condition_holds() {
        let mut tracker = tracker();
        let mut layout = layout();
        layout.content = vec![LayoutNode::When(
            Box::new(Condition::Item {
                item: item_id("bow"),
                at_least: None,
            }),
            Box::new(item_node("bomb-bag")),
        )];

        let hidden = build_view(&tracker, &layout, &Theme::standard(), None);
        tracker.apply(Command::Advance(item_id("bow"))).unwrap();
        let shown = build_view(&tracker, &layout, &Theme::standard(), None);

        assert!(hidden.root.children.is_empty());
        assert_eq!(shown.root.children.len(), 1);
    }

    #[test]
    fn keys_follow_the_position_in_the_layout() {
        let tree = build_view(&tracker(), &layout(), &Theme::standard(), None);

        let row = &tree.root.children[0];

        assert_eq!(row.key, "layout.0");
        assert_eq!(row.children[1].key, "layout.0.1");
        assert_eq!(row.kind, ViewKind::Row { gap: 8 });
    }

    #[test]
    fn item_views_carry_the_item_id_for_inputs() {
        let tree = build_view(&tracker(), &layout(), &Theme::standard(), None);

        assert_eq!(items(&tree)[0].item, "oot/bow");
    }
}
