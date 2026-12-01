//! A game folder: `game.yaml` and the files it lists (docs/05-format-packs.md §4).

use crate::diagnostic::{Diagnostic, Diagnostics, Position};
use crate::files::PackFiles;
use crate::images::{ImageLookupError, find_image};
use crate::read::{self, MapReader};
use crate::yaml::{self, Node, Value};
use std::collections::BTreeSet;
use tracker_domain::asset::AssetPath;
use tracker_domain::game::Game;
use tracker_domain::id::{GameId, Identifier, ItemId, PackId};
use tracker_domain::item::{Counter, ItemDefinition, Progression, Step, Steps};

/// What reading a game needs to know about its pack.
pub struct GameContext<'a> {
    pub pack: &'a PackId,
    pub files: &'a PackFiles,
}

/// Reads `games/<id>/game.yaml` and the files it lists. `read_files` receives
/// every file read, for the "never used" warnings.
pub fn read_game(
    id: &Identifier,
    context: &GameContext<'_>,
    read_files: &mut BTreeSet<String>,
    diagnostics: &mut Diagnostics,
) -> Option<Game> {
    let game_id: GameId = GameId::new(id.clone());
    let game_file: String = format!("games/{id}/game.yaml");
    let node: Node = load(&game_file, context.files, read_files, diagnostics)?;
    let mut map: MapReader<'_> = MapReader::of(&node, &game_file, diagnostics)?;
    let name: Option<String> = map
        .required("name", diagnostics)
        .and_then(|value| read::text(value, diagnostics));
    let file_names: Vec<Identifier> = match map.optional("files") {
        Some(value) => read::identifiers(value, diagnostics),
        None => Vec::new(),
    };
    map.finish(diagnostics);

    let mut items: Vec<ItemDefinition> = Vec::new();
    for file_name in file_names {
        let path: String = format!("games/{id}/{file_name}.yaml");
        let Some(file_node) = load(&path, context.files, read_files, diagnostics) else {
            continue;
        };
        let Some(mut file_map) = MapReader::of(&file_node, &path, diagnostics) else {
            continue;
        };
        if let Some(items_node) = file_map.optional("items") {
            items.extend(read_items(items_node, &game_id, context, diagnostics));
        }
        file_map.finish(diagnostics);
    }
    report_duplicate_items(&items, diagnostics, &game_file);
    Some(Game {
        id: game_id,
        name: name?,
        items,
    })
}

/// Reads and parses a YAML file of the pack.
pub fn load(
    path: &str,
    files: &PackFiles,
    read_files: &mut BTreeSet<String>,
    diagnostics: &mut Diagnostics,
) -> Option<Node> {
    read_files.insert(path.to_string());
    let Some(text) = files.text(path) else {
        diagnostics.push(Diagnostic::file_error(
            path.to_string(),
            "this file is referenced but does not exist".to_string(),
        ));
        return None;
    };
    match yaml::parse(path, text) {
        Ok(node) => Some(node),
        Err(errors) => {
            for error in errors {
                diagnostics.push(error);
            }
            None
        }
    }
}

fn read_items(
    node: &Node,
    game: &GameId,
    context: &GameContext<'_>,
    diagnostics: &mut Diagnostics,
) -> Vec<ItemDefinition> {
    let Value::Map(entries) = &node.value else {
        diagnostics.error(
            &node.position,
            format!("`items` must be a map of items, not {}", node.value.kind()),
        );
        return Vec::new();
    };
    let mut items: Vec<ItemDefinition> = Vec::new();
    for (key, value) in entries {
        let Some(name) = read::identifier_from(&key.text, &key.position, diagnostics) else {
            continue;
        };
        if let Some(item) = read_item(name, value, game, context, diagnostics) {
            items.push(item);
        }
    }
    items
}

/// One item: `fire-arrow: Fire Arrow`, or a map with `name`, `steps`, `counter`…
fn read_item(
    name: Identifier,
    node: &Node,
    game: &GameId,
    context: &GameContext<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<ItemDefinition> {
    let id: ItemId = ItemId::new(game.clone(), name.clone());
    if let Value::Text(display_name) = &node.value {
        let image: AssetPath =
            find_item_image(name.as_str(), &node.position, game, context, diagnostics)?;
        return Some(ItemDefinition::new(
            id,
            display_name.clone(),
            image,
            Progression::Toggle,
        ));
    }
    let mut map: MapReader<'_> = MapReader::of(node, &format!("the item `{name}`"), diagnostics)?;
    let display_name: Option<String> = map
        .required("name", diagnostics)
        .and_then(|value| read::text(value, diagnostics));
    let image_name: String = match map.optional("image") {
        Some(value) => read::text(value, diagnostics)?,
        None => name.as_str().to_string(),
    };
    let image: Option<AssetPath> =
        find_item_image(&image_name, &node.position, game, context, diagnostics);
    let steps_node: Option<&Node> = map.optional("steps");
    let counter_node: Option<&Node> = map.optional("counter");
    let default_node: Option<&Node> = map.optional("default");
    map.finish(diagnostics);

    if let (Some(steps), Some(_)) = (steps_node, counter_node) {
        diagnostics.error(
            &steps.position,
            "an item has `steps` or `counter`, not both".to_string(),
        );
        return None;
    }
    let display_name: String = display_name?;
    let image: AssetPath = image?;
    let progression: Progression = match (steps_node, counter_node) {
        (Some(steps), _) => Progression::Steps(read_steps(
            steps,
            &display_name,
            &image,
            game,
            context,
            diagnostics,
        )?),
        (None, Some(counter)) => Progression::Counter(read_counter(counter, diagnostics)?),
        (None, None) => Progression::Toggle,
    };
    let item: ItemDefinition = ItemDefinition::new(id, display_name, image, progression);
    match default_node {
        Some(value) => apply_default(item, value, diagnostics),
        None => Some(item),
    }
}

fn read_steps(
    node: &Node,
    item_name: &str,
    item_image: &AssetPath,
    game: &GameId,
    context: &GameContext<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Steps> {
    let entries: &[Node] = read::list(node, diagnostics)?;
    let mut steps: Vec<Step> = Vec::new();
    for entry in entries {
        let mut map: MapReader<'_> = match MapReader::of(entry, "a step", diagnostics) {
            Some(map) => map,
            None => continue,
        };
        let name: String = match map.optional("name") {
            Some(value) => read::text(value, diagnostics).unwrap_or_default(),
            None => item_name.to_string(),
        };
        let image: Option<AssetPath> = match map.optional("image") {
            Some(value) => read::text(value, diagnostics).and_then(|image_name| {
                find_item_image(&image_name, &value.position, game, context, diagnostics)
            }),
            None => Some(item_image.clone()),
        };
        let text: Option<String> = map
            .optional("text")
            .and_then(|value| read::text(value, diagnostics));
        map.finish(diagnostics);
        if let Some(image) = image {
            steps.push(Step { name, image, text });
        }
    }
    match Steps::new(steps) {
        Ok(steps) => Some(steps),
        Err(_) => {
            diagnostics.error(
                &node.position,
                "`steps` needs at least one step".to_string(),
            );
            None
        }
    }
}

fn read_counter(node: &Node, diagnostics: &mut Diagnostics) -> Option<Counter> {
    let mut map: MapReader<'_> = MapReader::of(node, "`counter`", diagnostics)?;
    let max: Option<u32> = map
        .required("max", diagnostics)
        .and_then(|value| read::unsigned(value, diagnostics));
    let min: Option<u32> = match map.optional("min") {
        Some(value) => read::unsigned(value, diagnostics),
        None => Some(0),
    };
    let step: Option<u32> = match map.optional("step") {
        Some(value) => read::unsigned(value, diagnostics),
        None => Some(1),
    };
    map.finish(diagnostics);
    match Counter::with_bounds(min?, max?, step?) {
        Ok(counter) => Some(counter),
        Err(error) => {
            diagnostics.error(&node.position, error.to_string());
            None
        }
    }
}

/// `default: true` for a toggle, a step number or a value otherwise.
fn apply_default(
    item: ItemDefinition,
    node: &Node,
    diagnostics: &mut Diagnostics,
) -> Option<ItemDefinition> {
    let start: u32 = match (&node.value, item.progression()) {
        (Value::Boolean(obtained), Progression::Toggle) => u32::from(*obtained),
        (Value::Integer(_), Progression::Steps(_) | Progression::Counter(_)) => {
            read::unsigned(node, diagnostics)?
        }
        (_, Progression::Toggle) => {
            diagnostics.error(
                &node.position,
                "`default` of a simple item is true or false".to_string(),
            );
            return None;
        }
        (_, Progression::Steps(_) | Progression::Counter(_)) => {
            diagnostics.error(
                &node.position,
                "`default` of an item with steps or a counter is a whole number".to_string(),
            );
            return None;
        }
    };
    match item.starting_at(start) {
        Ok(item) => Some(item),
        Err(error) => {
            diagnostics.error(&node.position, error.to_string());
            None
        }
    }
}

fn find_item_image(
    name: &str,
    position: &Position,
    game: &GameId,
    context: &GameContext<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<AssetPath> {
    match find_image(name, game, context.files) {
        Ok(path) => Some(AssetPath::new(context.pack.clone(), path)),
        Err(ImageLookupError::NotFound { searched }) => {
            diagnostics.error(
                position,
                format!(
                    "no image called `{name}`: add one of {}",
                    searched.join(", ")
                ),
            );
            None
        }
        Err(ImageLookupError::Ambiguous { found }) => {
            diagnostics.error(
                position,
                format!(
                    "the image `{name}` exists twice: {}; keep only one",
                    found.join(" and ")
                ),
            );
            None
        }
    }
}

fn report_duplicate_items(items: &[ItemDefinition], diagnostics: &mut Diagnostics, file: &str) {
    let mut seen: BTreeSet<&ItemId> = BTreeSet::new();
    for item in items {
        if !seen.insert(item.id()) {
            diagnostics.push(Diagnostic::file_error(
                file.to_string(),
                format!("the item `{}` is defined twice", item.id()),
            ));
        }
    }
}
