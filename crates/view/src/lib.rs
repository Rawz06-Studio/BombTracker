//! Builds the view tree the renderer draws, from the state and the layouts.
//!
//! Layer 3 of the Clean Architecture (docs/03-rules.md §2.3). The tree is fully
//! resolved: the renderer decides nothing, it only turns nodes into elements
//! (docs/06-architecture.md §4.2).

pub mod theme;
pub mod tree;

use crate::theme::Theme;
use crate::tree::{AssetRef, ItemView, Region, ViewKind, ViewNode, ViewTree};
use tracker_domain::asset::Image;
use tracker_domain::id::ItemId;
use tracker_domain::item::{ItemDefinition, ItemState, Progression};
use tracker_domain::layout::{Layout, LayoutNode};
use tracker_domain::tracker::Tracker;

/// The view of `layout` for the current state of `tracker`.
pub fn build_view(tracker: &Tracker, layout: &Layout, theme: &Theme) -> ViewTree {
    let builder: Builder<'_> = Builder { tracker, theme };
    let children: Vec<ViewNode> = builder.children(&layout.content, "layout");
    ViewTree {
        root: ViewNode {
            key: "layout".to_string(),
            kind: ViewKind::Column { gap: theme.gap },
            children,
        },
        background: theme.background.clone(),
    }
}

struct Builder<'a> {
    tracker: &'a Tracker,
    theme: &'a Theme,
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
                    columns: grid.columns(),
                    gap: grid.gap.unwrap_or(self.theme.gap),
                },
                self.children(&grid.children, key),
            ),
            LayoutNode::Item(item) => (ViewKind::Item(self.item(item)?), Vec::new()),
            LayoutNode::Text(text) => (
                ViewKind::Text {
                    text: text.clone(),
                    color: self.theme.text_color.clone(),
                },
                Vec::new(),
            ),
            LayoutNode::Spacer(size) => (ViewKind::Spacer { size: *size }, Vec::new()),
        };
        Some(ViewNode {
            key: key.to_string(),
            kind,
            children,
        })
    }

    /// How an item looks: its current image, its text, dimmed if missing.
    fn item(&self, id: &ItemId) -> Option<ItemView> {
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
        let text_color: String = if at_max && obtained {
            self.theme.max_color.clone()
        } else {
            self.theme.text_color.clone()
        };
        let mark: Option<String> = state
            .marks
            .first()
            .filter(|value| **value > 0)
            .and_then(|_| definition.mark_value(&state, 0))
            .map(|value| value.label.clone());
        Some(ItemView {
            item: id.to_string(),
            name,
            image: AssetRef {
                pack: image.asset.pack().as_str().to_string(),
                path: image.asset.path().to_string(),
                region: image.region.map(|region| Region {
                    x: region.x,
                    y: region.y,
                    width: region.width,
                    height: region.height,
                }),
            },
            text,
            text_color,
            mark,
            mark_color: self.theme.mark_color.clone(),
            size: self.theme.item_size,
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
    use tracker_domain::id::{GameId, Identifier, LayoutId, PackId};
    use tracker_domain::item::{Counter, Step, Steps};
    use tracker_domain::layout::Container;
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

    fn layout() -> Layout {
        Layout {
            id: LayoutId::new(pack(), identifier("compact")),
            name: "Compact".to_string(),
            content: vec![LayoutNode::Row(Container {
                gap: Some(8),
                children: vec![
                    LayoutNode::Item(item_id("bow")),
                    LayoutNode::Item(item_id("bomb-bag")),
                    LayoutNode::Item(item_id("gold-skulltula")),
                ],
            })],
        }
    }

    fn items(tree: &ViewTree) -> Vec<ItemView> {
        tree.root.children[0]
            .children
            .iter()
            .filter_map(|node| match &node.kind {
                ViewKind::Item(item) => Some(item.clone()),
                ViewKind::Row { .. }
                | ViewKind::Column { .. }
                | ViewKind::Grid { .. }
                | ViewKind::Text { .. }
                | ViewKind::Spacer { .. } => None,
            })
            .collect()
    }

    #[test]
    fn missing_items_are_dimmed_and_gray() {
        let tree = build_view(&tracker(), &layout(), &Theme::standard());

        let bow = &items(&tree)[0];

        assert_eq!(bow.opacity, 0.5);
        assert!(bow.grayscale);
    }

    #[test]
    fn obtained_items_are_fully_visible() {
        let mut tracker = tracker();
        tracker.apply(Command::Advance(item_id("bow"))).unwrap();

        let tree = build_view(&tracker, &layout(), &Theme::standard());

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

        let tree = build_view(&tracker, &layout(), &Theme::standard());

        let bomb_bag = &items(&tree)[1];
        assert_eq!(bomb_bag.text.as_deref(), Some("40"));
        assert_eq!(bomb_bag.text_color, Theme::standard().max_color);
    }

    #[test]
    fn a_missing_steps_item_shows_its_first_step_without_text() {
        let tree = build_view(&tracker(), &layout(), &Theme::standard());

        let bomb_bag = &items(&tree)[1];

        assert_eq!(bomb_bag.text, None);
    }

    #[test]
    fn counters_show_their_value_once_above_the_minimum() {
        let mut tracker = tracker();
        tracker
            .apply(Command::Advance(item_id("gold-skulltula")))
            .unwrap();

        let tree = build_view(&tracker, &layout(), &Theme::standard());

        assert_eq!(items(&tree)[2].text.as_deref(), Some("1"));
    }

    #[test]
    fn keys_follow_the_position_in_the_layout() {
        let tree = build_view(&tracker(), &layout(), &Theme::standard());

        let row = &tree.root.children[0];

        assert_eq!(row.key, "layout.0");
        assert_eq!(row.children[1].key, "layout.0.1");
        assert_eq!(row.kind, ViewKind::Row { gap: 8 });
    }

    #[test]
    fn item_views_carry_the_item_id_for_inputs() {
        let tree = build_view(&tracker(), &layout(), &Theme::standard());

        assert_eq!(items(&tree)[0].item, "oot/bow");
    }
}
