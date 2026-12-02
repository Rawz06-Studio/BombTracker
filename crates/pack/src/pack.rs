//! Reads a whole pack, following the loading tree from `pack.yaml`
//! (docs/05-format-packs.md §2).

use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::files::PackFiles;
use crate::game::{GameContext, load, read_game};
use crate::layout::{LayoutContext, ReadState, read_layout, theme_of};
use crate::manifest::{MANIFEST_FILE, Manifest, read_manifest};
use crate::preset::{PresetContext, read_preset};
use crate::theme::read_theme;
use crate::yaml::Node;
use std::collections::{BTreeMap, BTreeSet};
use tracker_domain::composition::Preset;
use tracker_domain::game::Game;
use tracker_domain::hint::HintCatalog;
use tracker_domain::id::{GameId, Identifier, ItemId, LayoutId, PackId};
use tracker_domain::item::ItemDefinition;
use tracker_domain::item::Progression;
use tracker_domain::layout::{Layout, LayoutNode, LinkLabel};
use tracker_domain::theme::Theme;

/// A pack read without errors.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedPack {
    pub id: PackId,
    pub name: String,
    pub version: String,
    pub tracker: String,
    pub authors: Vec<String>,
    pub description: Option<String>,
    pub games: Vec<Game>,
    /// The layouts offered to the player, in the order of `pack.yaml`.
    pub layouts: Vec<Layout>,
    /// The themes the layouts use, by name.
    pub themes: BTreeMap<Identifier, Theme>,
    /// Ready-made compositions, in the order of `pack.yaml`.
    pub presets: Vec<Preset>,
}

/// The result of reading a pack: the pack if it has no error, and every
/// error and warning found.
#[derive(Debug, Clone, PartialEq)]
pub struct PackReport {
    pub pack: Option<LoadedPack>,
    pub diagnostics: Vec<Diagnostic>,
}

/// Reads the pack made of `files`.
pub fn read_pack(files: &PackFiles) -> PackReport {
    let mut diagnostics: Diagnostics = Diagnostics::new();
    let mut read_files: BTreeSet<String> = BTreeSet::new();
    let pack: Option<LoadedPack> = read_everything(files, &mut read_files, &mut diagnostics);
    warn_about_unused_files(files, &read_files, &mut diagnostics);
    if let Some(loaded) = &pack {
        warn_about_unused_assets(files, loaded, &mut diagnostics);
    }
    let pack: Option<LoadedPack> = if diagnostics.has_errors() { None } else { pack };
    PackReport {
        pack,
        diagnostics: diagnostics.into_vec(),
    }
}

fn read_everything(
    files: &PackFiles,
    read_files: &mut BTreeSet<String>,
    diagnostics: &mut Diagnostics,
) -> Option<LoadedPack> {
    let manifest_node: Node = load(MANIFEST_FILE, files, read_files, diagnostics)?;
    let manifest: Manifest = read_manifest(&manifest_node, diagnostics)?;

    let game_context: GameContext<'_> = GameContext {
        pack: &manifest.id,
        files,
    };
    let games: Vec<Game> = manifest
        .games
        .iter()
        .filter_map(|game| read_game(game, &game_context, read_files, diagnostics))
        .collect();

    let items: BTreeMap<ItemId, ItemDefinition> = games
        .iter()
        .flat_map(|game| {
            game.items
                .iter()
                .map(|item| (item.id().clone(), item.clone()))
        })
        .collect();
    let hint_catalogs: BTreeMap<GameId, HintCatalog> = games
        .iter()
        .map(|game| (game.id.clone(), game.hints.clone()))
        .collect();
    let mut themes: BTreeMap<Identifier, Theme> = BTreeMap::new();
    let mut layouts: Vec<Layout> = Vec::new();
    for name in &manifest.layouts {
        let path: String = format!("layouts/{name}.yaml");
        let Some(node) = load(&path, files, read_files, diagnostics) else {
            continue;
        };
        let theme_name: Option<Identifier> = theme_of(&node, diagnostics);
        if let Some(theme_name) = &theme_name
            && !themes.contains_key(theme_name)
        {
            let theme_path: String = format!("themes/{theme_name}.yaml");
            if let Some(theme) = load(&theme_path, files, read_files, diagnostics)
                .and_then(|theme_node| read_theme(&theme_node, &manifest.id, files, diagnostics))
            {
                themes.insert(theme_name.clone(), theme);
            }
        }
        let styles: BTreeSet<Identifier> = theme_name
            .as_ref()
            .and_then(|theme_name| themes.get(theme_name))
            .map(|theme| theme.styles.keys().cloned().collect())
            .unwrap_or_default();
        let layout_context: LayoutContext<'_> = LayoutContext {
            items: &items,
            hint_catalogs: &hint_catalogs,
            theme: theme_name.as_ref(),
            styles: &styles,
            files,
            pack: &manifest.id,
        };
        let id: LayoutId = LayoutId::new(manifest.id.clone(), name.clone());
        let mut state: ReadState<'_> = ReadState::new(diagnostics, read_files);
        if let Some(layout) = read_layout(id, &node, &layout_context, &mut state) {
            layouts.push(layout);
        }
    }

    let layout_names: BTreeSet<Identifier> = manifest.layouts.iter().cloned().collect();
    let preset_context: PresetContext<'_> = PresetContext {
        pack: &manifest.id,
        layouts: &layout_names,
    };
    let mut presets: Vec<Preset> = Vec::new();
    for name in &manifest.presets {
        let path: String = format!("presets/{name}.yaml");
        let Some(node) = load(&path, files, read_files, diagnostics) else {
            continue;
        };
        let id: LayoutId = LayoutId::new(manifest.id.clone(), name.clone());
        presets.extend(read_preset(id, &node, &preset_context, diagnostics));
    }

    Some(LoadedPack {
        id: manifest.id,
        name: manifest.name,
        version: manifest.version,
        tracker: manifest.tracker,
        authors: manifest.authors,
        description: manifest.description,
        games,
        layouts,
        themes,
        presets,
    })
}

/// The extensions of the files a pack displays: images and fonts.
const ASSET_EXTENSIONS: [&str; 6] = ["png", "svg", "webp", "ttf", "otf", "woff2"];

/// Images and fonts that no item, layout or theme uses (docs/05-format-packs.md §9).
fn warn_about_unused_assets(files: &PackFiles, pack: &LoadedPack, diagnostics: &mut Diagnostics) {
    let mut used: BTreeSet<String> = BTreeSet::new();
    for item in pack.games.iter().flat_map(|game| &game.items) {
        used.insert(item.image().asset.path().to_string());
        if let Progression::Steps(steps) = item.progression() {
            for step in steps.as_slice() {
                used.insert(step.image.asset.path().to_string());
            }
        }
    }
    for layout in &pack.layouts {
        collect_layout_assets(&layout.content, &mut used);
    }
    for theme in pack.themes.values() {
        if let Some(font) = &theme.font.file {
            used.insert(font.path().to_string());
        }
    }
    for path in files.paths() {
        let is_asset: bool = path
            .rsplit_once('.')
            .is_some_and(|(_, extension)| ASSET_EXTENSIONS.contains(&extension));
        if is_asset && !used.contains(path) {
            diagnostics.push(Diagnostic::file_warning(
                path.to_string(),
                "this file is not used by any item, layout or theme".to_string(),
            ));
        }
    }
}

fn collect_layout_assets(nodes: &[LayoutNode], used: &mut BTreeSet<String>) {
    for node in nodes {
        match node {
            LayoutNode::Row(container) | LayoutNode::Column(container) => {
                collect_layout_assets(&container.children, used);
            }
            LayoutNode::Grid(grid) => collect_layout_assets(&grid.children, used),
            LayoutNode::Image(image) => {
                used.insert(image.image.asset.path().to_string());
            }
            LayoutNode::Link(link) => {
                if let LinkLabel::Image(image) = &link.label {
                    used.insert(image.asset.path().to_string());
                }
            }
            LayoutNode::Popup(popup) => collect_layout_assets(&popup.content, used),
            LayoutNode::When(_, inner) => {
                collect_layout_assets(std::slice::from_ref(inner.as_ref()), used)
            }
            LayoutNode::Item(_)
            | LayoutNode::Text(_)
            | LayoutNode::Spacer(_)
            | LayoutNode::Note(_)
            | LayoutNode::Hints(_) => {}
        }
    }
}

/// YAML files that nothing references are not read (docs/05-format-packs.md §2).
fn warn_about_unused_files(
    files: &PackFiles,
    read_files: &BTreeSet<String>,
    diagnostics: &mut Diagnostics,
) {
    for path in files.text_paths() {
        if !read_files.contains(path) {
            diagnostics.push(Diagnostic::file_warning(
                path.to_string(),
                "this file is not used: nothing references it".to_string(),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::{Location, Position, Severity};
    use tracker_domain::composition::Arrangement;
    use tracker_domain::layout::{Action, GridColumns, Resize};

    fn pack_files(extra: &[(&str, &str)]) -> PackFiles {
        let mut files = PackFiles::new();
        let base: [(&str, &str); 4] = [
            (
                "pack.yaml",
                "id: oot-test\nname: OoT Test\nversion: 1.0.0\ntracker: \"0.1\"\ngames: [oot]\nlayouts: [compact]\n",
            ),
            (
                "games/oot/game.yaml",
                "name: Ocarina of Time\nfiles: [items]\n",
            ),
            (
                "games/oot/items.yaml",
                "items:\n  fire-arrow: Fire Arrow\n  hookshot:\n    name: Hookshot\n    steps:\n      - { name: Hookshot }\n      - { name: Longshot, image: longshot }\n  bomb-bag:\n    name: Bomb Bag\n    steps:\n      - { text: \"20\" }\n      - { text: 30 }\n  gold-skulltula:\n    name: Gold Skulltula Token\n    counter: { max: 100 }\n  kokiri-sword:\n    name: Kokiri Sword\n    default: true\n",
            ),
            (
                "layouts/compact.yaml",
                "name: Compact\ngame: oot\ncontent:\n  - row: [fire-arrow, hookshot]\n  - grid:\n      columns: 2\n      gap: 4\n      items: [bomb-bag, gold-skulltula, kokiri-sword]\n",
            ),
        ];
        for (path, content) in base.iter().chain(extra.iter()) {
            files.add_text(path.to_string(), content.to_string());
        }
        for image in [
            "fire-arrow",
            "hookshot",
            "longshot",
            "bomb-bag",
            "gold-skulltula",
            "kokiri-sword",
        ] {
            files.add_path(format!("games/oot/images/{image}.png"));
        }
        files
    }

    fn messages(report: &PackReport) -> Vec<String> {
        report
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.clone())
            .collect()
    }

    #[test]
    fn a_valid_pack_is_read_with_its_games_and_layouts() {
        let report = read_pack(&pack_files(&[]));

        assert_eq!(messages(&report), Vec::<String>::new());
        let pack = report.pack.unwrap();
        assert_eq!(pack.id.as_str(), "oot-test");
        assert_eq!(pack.games[0].items.len(), 5);
        assert_eq!(pack.layouts[0].content.len(), 2);
    }

    #[test]
    fn items_get_their_progression_and_image() {
        let pack = read_pack(&pack_files(&[])).pack.unwrap();

        let items = &pack.games[0].items;
        let hookshot = items.iter().find(|item| item.name() == "Hookshot").unwrap();
        let Progression::Steps(steps) = hookshot.progression() else {
            panic!("the hookshot has steps");
        };
        assert_eq!(
            steps.as_slice()[0].image.asset.path(),
            "games/oot/images/hookshot.png"
        );
        assert_eq!(
            steps.as_slice()[1].image.asset.path(),
            "games/oot/images/longshot.png"
        );
        let bomb_bag = items.iter().find(|item| item.name() == "Bomb Bag").unwrap();
        let Progression::Steps(bag_steps) = bomb_bag.progression() else {
            panic!("the bomb bag has steps");
        };
        assert_eq!(bag_steps.as_slice()[1].text.as_deref(), Some("30"));
        let sword = items
            .iter()
            .find(|item| item.name() == "Kokiri Sword")
            .unwrap();
        assert_eq!(sword.initial_state().progress, 1);
    }

    #[test]
    fn an_unknown_item_in_a_layout_points_to_its_line() {
        let files = pack_files(&[(
            "layouts/compact.yaml",
            "name: Compact\ngame: oot\ncontent:\n  - row: [fire-arrow, hookshoot]\n",
        )]);

        let report = read_pack(&files);

        assert_eq!(report.pack, None);
        assert_eq!(
            messages(&report),
            vec!["unknown item `oot/hookshoot`: did you mean `hookshot`?"]
        );
        assert_eq!(
            report.diagnostics[0].location,
            Location::At(Position {
                file: "layouts/compact.yaml".to_string(),
                line: 4,
                column: 23,
            })
        );
    }

    #[test]
    fn a_missing_image_is_an_error() {
        let files = pack_files(&[("games/oot/items.yaml", "items:\n  din-fire: Din's Fire\n")]);

        let report = read_pack(&files);

        assert!(messages(&report)[0].starts_with("no image called `din-fire`"));
    }

    #[test]
    fn steps_and_counter_together_are_refused() {
        let files = pack_files(&[(
            "games/oot/items.yaml",
            "items:\n  bow:\n    name: Bow\n    steps: [{ text: \"30\" }]\n    counter: { max: 3 }\n",
        )]);

        let report = read_pack(&files);

        assert!(
            messages(&report).contains(&"an item has `steps` or `counter`, not both".to_string())
        );
    }

    #[test]
    fn a_referenced_file_that_does_not_exist_is_an_error() {
        let files = pack_files(&[(
            "games/oot/game.yaml",
            "name: Ocarina of Time\nfiles: [items, songs]\n",
        )]);

        let report = read_pack(&files);

        assert!(report.diagnostics.iter().any(|diagnostic| {
            diagnostic.location == Location::File("games/oot/songs.yaml".to_string())
        }));
    }

    #[test]
    fn a_file_nobody_references_gives_a_warning_only() {
        let files = pack_files(&[("games/oot/items-old.yaml", "items: {}\n")]);

        let report = read_pack(&files);

        assert!(report.pack.is_some());
        assert_eq!(report.diagnostics.len(), 1);
        assert_eq!(report.diagnostics[0].severity, Severity::Warning);
    }

    #[test]
    fn items_of_another_game_need_their_prefix() {
        let files = pack_files(&[(
            "layouts/compact.yaml",
            "name: Compact\ncontent:\n  - oot/hookshot\n  - hookshot\n",
        )]);

        let report = read_pack(&files);

        let pack_layout_error = messages(&report);
        assert_eq!(pack_layout_error.len(), 1);
        assert!(pack_layout_error[0].contains("has no game"));
    }

    #[test]
    fn marks_come_from_game_lists_or_inline_values() {
        let files = pack_files(&[
            (
                "games/oot/game.yaml",
                "name: Ocarina of Time\nfiles: [items]\nlists:\n  dungeons:\n    - { id: unknown, label: \"?\" }\n    - { id: forest, label: FOR }\n    - fire\n",
            ),
            (
                "games/oot/items.yaml",
                "items:\n  fire-arrow:\n    name: Forest Medallion\n    marks: { dungeon: dungeons }\n  hookshot:\n    name: Forest Small Key\n    marks:\n      mode: [vanilla, mq]\n    counter:\n      max: { vanilla: 5, mq: 6 }\n",
            ),
            (
                "layouts/compact.yaml",
                "name: Compact\ngame: oot\ncontent: [fire-arrow, hookshot]\n",
            ),
        ]);

        let report = read_pack(&files);

        // Images of the base files are now unused: only warnings.
        assert!(
            report
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity == Severity::Warning)
        );
        let pack = report.pack.unwrap();
        let medallion = &pack.games[0].items[0];
        assert_eq!(medallion.marks()[0].values()[1].label, "FOR");
        assert_eq!(medallion.marks()[0].values()[2].label, "fire");
        let keys = &pack.games[0].items[1];
        let master_quest = keys.cycle_mark(&keys.initial_state(), 0);
        assert_eq!(keys.highest_progress(&master_quest), 6);
    }

    #[test]
    fn an_unknown_list_is_an_error() {
        let files = pack_files(&[(
            "games/oot/items.yaml",
            "items:\n  fire-arrow:\n    name: Forest Medallion\n    marks: { dungeon: dungeonz }\n",
        )]);

        let report = read_pack(&files);

        assert!(messages(&report)[0].starts_with("unknown list `dungeonz`"));
    }

    #[test]
    fn a_maximum_per_value_must_match_a_mark() {
        let files = pack_files(&[(
            "games/oot/items.yaml",
            "items:\n  hookshot:\n    name: Keys\n    marks: { mode: [vanilla, mq] }\n    counter: { max: { vanilla: 5 } }\n",
        )]);

        let report = read_pack(&files);

        assert!(
            messages(&report).contains(
                &"a maximum per value needs a mark with exactly these values".to_string()
            )
        );
    }

    #[test]
    fn a_layout_reads_its_theme_and_styles() {
        let files = pack_files(&[
            (
                "layouts/compact.yaml",
                "name: Compact\ngame: oot\ntheme: dark\ncontent:\n  - text: Items\n    style: title\n  - item: hookshot\n    style: big\n",
            ),
            (
                "themes/dark.yaml",
                "background: \"#101010\"\nitem:\n  size: 40\n  missing: { opacity: 0.3, grayscale: false }\n  rendering: pixelated\nstyles:\n  big: { size: 48 }\n  title: { color: \"#FFD200\", font: { size: 14 } }\n",
            ),
        ]);

        let report = read_pack(&files);

        assert_eq!(messages(&report), Vec::<String>::new());
        let pack = report.pack.unwrap();
        let theme = pack.themes.values().next().unwrap();
        assert_eq!(theme.background.as_str(), "#101010");
        assert_eq!(theme.item_size, 40);
        assert_eq!(theme.missing_opacity, 0.3);
        assert_eq!(theme.styles.len(), 2);
        assert_eq!(pack.layouts[0].theme.as_ref().unwrap().as_str(), "dark");
    }

    #[test]
    fn an_unknown_style_points_to_the_theme() {
        let files = pack_files(&[
            (
                "layouts/compact.yaml",
                "name: Compact\ngame: oot\ntheme: dark\ncontent:\n  - item: hookshot\n    style: huge\n",
            ),
            ("themes/dark.yaml", "styles:\n  big: { size: 48 }\n"),
        ]);

        let report = read_pack(&files);

        assert_eq!(
            messages(&report),
            vec!["unknown style `huge`: define it under `styles:` in themes/dark.yaml"]
        );
    }

    #[test]
    fn a_bad_color_and_an_unknown_node_option_are_reported() {
        let files = pack_files(&[
            (
                "layouts/compact.yaml",
                "name: Compact\ngame: oot\ntheme: dark\ncontent:\n  - item: hookshot\n    colour: red\n",
            ),
            ("themes/dark.yaml", "background: red\n"),
        ]);

        let report = read_pack(&files);

        assert_eq!(
            messages(&report),
            vec![
                "`red` is not a color: write it like \"#1C2E31\"",
                "unknown key `colour`"
            ]
        );
    }

    #[test]
    fn a_fragment_adds_its_nodes_where_it_is_included() {
        let files = pack_files(&[
            (
                "layouts/compact.yaml",
                "name: Compact\ngame: oot\ncontent:\n  - row:\n      - fire-arrow\n      - include: arrows\n",
            ),
            (
                "layouts/arrows.yaml",
                "fragment: true\ncontent: [hookshot, bomb-bag]\n",
            ),
        ]);

        let report = read_pack(&files);

        assert_eq!(messages(&report), Vec::<String>::new());
        let LayoutNode::Row(row) = &report.pack.unwrap().layouts[0].content[0] else {
            panic!("the first node is a row");
        };
        assert_eq!(row.children.len(), 3);
    }

    #[test]
    fn fragments_that_include_each_other_are_refused() {
        let files = pack_files(&[
            (
                "layouts/compact.yaml",
                "name: Compact\ngame: oot\ncontent:\n  - include: a\n",
            ),
            (
                "layouts/a.yaml",
                "fragment: true\ncontent:\n  - include: b\n",
            ),
            (
                "layouts/b.yaml",
                "fragment: true\ncontent:\n  - include: a\n",
            ),
        ]);

        let report = read_pack(&files);

        assert_eq!(
            messages(&report),
            vec!["these fragments include each other: a → b → a"]
        );
    }

    #[test]
    fn a_layout_file_without_fragment_cannot_be_included() {
        let files = pack_files(&[
            (
                "layouts/compact.yaml",
                "name: Compact\ngame: oot\ncontent:\n  - include: other\n",
            ),
            ("layouts/other.yaml", "name: Other\ncontent: []\n"),
        ]);

        let report = read_pack(&files);

        assert!(
            messages(&report)
                .iter()
                .any(|message| message.contains("is not a fragment"))
        );
    }

    #[test]
    fn visible_if_wraps_the_node_in_a_condition() {
        let files = pack_files(&[(
            "layouts/compact.yaml",
            "name: Compact\ngame: oot\ncontent:\n  - item: bomb-bag\n    visible_if: { all: [ { item: hookshot, at_least: 2 }, { not: { item: fire-arrow } } ] }\n",
        )]);

        let report = read_pack(&files);

        assert_eq!(messages(&report), Vec::<String>::new());
        let LayoutNode::When(condition, _) = &report.pack.unwrap().layouts[0].content[0] else {
            panic!("the node is conditional");
        };
        assert!(matches!(
            **condition,
            tracker_domain::layout::Condition::All(_)
        ));
    }

    #[test]
    fn conditions_on_unknown_marks_are_reported() {
        let files = pack_files(&[(
            "layouts/compact.yaml",
            "name: Compact\ngame: oot\ncontent:\n  - item: bomb-bag\n    visible_if: { item: hookshot, mark: { mode: mq } }\n",
        )]);

        let report = read_pack(&files);

        assert_eq!(
            messages(&report),
            vec!["the item `oot/hookshot` has no mark `mode`"]
        );
    }

    #[test]
    fn images_links_notes_and_popups_are_read() {
        let mut files = pack_files(&[(
            "layouts/compact.yaml",
            "name: Compact\ngame: oot\ncontent:\n  - image: separator\n    size: 8\n  - link: https://ootrandomizer.com\n    text: OoTR\n  - note: notes\n    lines: 2\n  - popup:\n      trigger: bomb-bag\n      content: [hookshot]\n",
        )]);
        files.add_path("images/separator.png".to_string());

        let report = read_pack(&files);

        assert_eq!(messages(&report), Vec::<String>::new());
        let content = &report.pack.unwrap().layouts[0].content;
        assert!(matches!(&content[0], LayoutNode::Image(image) if image.size == Some(8)));
        assert!(matches!(&content[1], LayoutNode::Link(_)));
        assert!(matches!(&content[2], LayoutNode::Note(note) if note.lines == 2));
        let LayoutNode::Popup(popup) = &content[3] else {
            panic!("the last node is a popup");
        };
        assert_eq!(popup.trigger.actions.left_click, Action::TogglePopup);
        assert_eq!(popup.content.len(), 1);
    }

    #[test]
    fn items_can_change_what_each_input_does() {
        let files = pack_files(&[(
            "layouts/compact.yaml",
            "name: Compact\ngame: oot\ncontent:\n  - item: bomb-bag\n    on: { left_click: retreat, right_click: advance, middle_click: nothing }\n",
        )]);

        let report = read_pack(&files);

        let LayoutNode::Item(item) = &report.pack.unwrap().layouts[0].content[0] else {
            panic!("the node is an item");
        };
        assert_eq!(item.actions.left_click, Action::Retreat);
        assert_eq!(item.actions.right_click, Action::Advance);
        assert_eq!(item.actions.middle_click, Action::Nothing);
        assert_eq!(item.actions.wheel_up, Action::Advance);
    }

    #[test]
    fn links_must_be_web_addresses() {
        let files = pack_files(&[(
            "layouts/compact.yaml",
            "name: Compact\ngame: oot\ncontent:\n  - link: file:///etc/passwd\n    text: Bad\n",
        )]);

        let report = read_pack(&files);

        assert_eq!(
            messages(&report),
            vec!["a link starts with https:// or http://"]
        );
    }

    #[test]
    fn an_image_nobody_uses_gives_a_warning() {
        let mut files = pack_files(&[]);
        files.add_path("games/oot/images/old-bow.png".to_string());

        let report = read_pack(&files);

        assert!(report.pack.is_some());
        assert_eq!(
            messages(&report),
            vec!["this file is not used by any item, layout or theme"]
        );
    }

    #[test]
    fn a_reflow_layout_can_use_automatic_columns() {
        let files = pack_files(&[(
            "layouts/compact.yaml",
            "name: Compact\ngame: oot\nresize: reflow\ncontent:\n  - grid:\n      columns: auto\n      items: [bomb-bag, hookshot]\n",
        )]);

        let report = read_pack(&files);

        assert_eq!(messages(&report), Vec::<String>::new());
        let layout = &report.pack.unwrap().layouts[0];
        assert_eq!(layout.resize, Resize::Reflow);
        let LayoutNode::Grid(grid) = &layout.content[0] else {
            panic!("the node is a grid");
        };
        assert_eq!(grid.columns(), GridColumns::Automatic);
    }

    #[test]
    fn layouts_scale_with_the_window_by_default() {
        let pack = read_pack(&pack_files(&[])).pack.unwrap();

        assert_eq!(pack.layouts[0].resize, Resize::Scale);
    }

    #[test]
    fn presets_arrange_layouts_with_shares() {
        let files = pack_files(&[
            (
                "pack.yaml",
                "id: oot-test\nname: OoT Test\nversion: 1.0.0\ntracker: \"0.1\"\ngames: [oot]\nlayouts: [compact, keys, hints]\npresets: [keysanity]\n",
            ),
            (
                "layouts/keys.yaml",
                "name: Keys\ngame: oot\ncontent: [hookshot]\n",
            ),
            (
                "layouts/hints.yaml",
                "name: Hints\ngame: oot\ncontent: [bomb-bag]\n",
            ),
            (
                "presets/keysanity.yaml",
                "name: Keysanity\narrangement:\n  row:\n    - compact: 70%\n    - column: [keys, hints]\n",
            ),
        ]);

        let report = read_pack(&files);

        assert_eq!(messages(&report), Vec::<String>::new());
        let preset = &report.pack.unwrap().presets[0];
        assert_eq!(preset.name, "Keysanity");
        let Some(Arrangement::Split(row)) = preset.composition.arrangement() else {
            panic!("the preset is a row");
        };
        assert_eq!(row.parts[0].share, 70);
        assert_eq!(row.parts[1].share, 30);
        assert_eq!(preset.composition.layouts().len(), 3);
    }

    #[test]
    fn a_preset_with_an_unknown_layout_is_reported() {
        let files = pack_files(&[
            (
                "pack.yaml",
                "id: oot-test\nname: OoT Test\nversion: 1.0.0\ntracker: \"0.1\"\ngames: [oot]\nlayouts: [compact]\npresets: [standard]\n",
            ),
            (
                "presets/standard.yaml",
                "name: Standard\nlayouts: [compcat]\n",
            ),
        ]);

        let report = read_pack(&files);

        assert!(messages(&report)[0].contains("did you mean `compact`?"));
    }

    #[test]
    fn hint_lists_use_the_kinds_and_locations_of_their_game() {
        let files = pack_files(&[
            (
                "games/oot/game.yaml",
                "name: Ocarina of Time\nfiles: [items]\nzones:\n  deku-tree: Deku Tree\n  lost-woods: Lost Woods\ngoals:\n  volvagia: Volvagia\nlocations:\n  frogs-2: Frogs 2\n  skull-mask: Skull Mask\nhint_kinds:\n  woth: { name: Way of the Hero, fields: [zone] }\n  always: { name: Always, fields: [location, item] }\n  path: { name: Path, fields: [zone, goal] }\n",
            ),
            (
                "layouts/compact.yaml",
                "name: Compact\ngame: oot\ncontent:\n  - hints: [woth]\n  - hints:\n      list: always\n      kinds: [always]\n      locations: [frogs-2, skull-mask]\n",
            ),
        ]);

        let report = read_pack(&files);

        assert!(
            report
                .diagnostics
                .iter()
                .all(|diagnostic| diagnostic.severity == Severity::Warning),
            "{:?}",
            messages(&report)
        );
        let pack = report.pack.unwrap();
        assert_eq!(pack.games[0].hints.zones.len(), 2);
        let LayoutNode::Hints(free) = &pack.layouts[0].content[0] else {
            panic!("the first node is a hint list");
        };
        assert_eq!(free.lines.count(), 5);
        let LayoutNode::Hints(always) = &pack.layouts[0].content[1] else {
            panic!("the second node is a hint list");
        };
        assert_eq!(always.lines.count(), 2);
    }

    #[test]
    fn hint_lists_report_unknown_kinds_and_locations() {
        let files = pack_files(&[
            (
                "games/oot/game.yaml",
                "name: Ocarina of Time\nfiles: [items]\nzones:\n  deku-tree: Deku Tree\n  lost-woods: Lost Woods\ngoals:\n  volvagia: Volvagia\nlocations:\n  frogs-2: Frogs 2\n  skull-mask: Skull Mask\nhint_kinds:\n  woth: { name: Way of the Hero, fields: [zone] }\n  always: { name: Always, fields: [location, item] }\n  path: { name: Path, fields: [zone, goal] }\n",
            ),
            (
                "layouts/compact.yaml",
                "name: Compact\ngame: oot\ncontent:\n  - hints: [wtoh]\n  - hints:\n      kinds: [always]\n      locations: [frog-2]\n",
            ),
        ]);

        let report = read_pack(&files);

        let found = messages(&report);
        assert!(
            found
                .iter()
                .any(|message| message.contains("did you mean `woth`?"))
        );
        assert!(
            found
                .iter()
                .any(|message| message.contains("did you mean `frogs-2`?"))
        );
    }

    #[test]
    fn layout_rows_hold_items() {
        let pack = read_pack(&pack_files(&[])).pack.unwrap();

        let LayoutNode::Row(row) = &pack.layouts[0].content[0] else {
            panic!("the first node is a row");
        };
        assert_eq!(row.children.len(), 2);
    }
}
