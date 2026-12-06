//! A game folder: `game.yaml` and the files it lists (docs/05-format-packs.md §4).

use crate::diagnostic::{Diagnostic, Diagnostics, Position};
use crate::files::PackFiles;
use crate::hints::{HintNodes, read_hint_catalog};
use crate::images::{ImageLookupError, ImageSource, Sheets, find_image, read_sheets};
use crate::placement::read_placement;
use crate::read::{self, MapReader};
use crate::suggest::with_suggestion;
use crate::yaml::{self, Node, Value};
use std::collections::{BTreeMap, BTreeSet};
use tracker_domain::asset::Image;
use tracker_domain::game::Game;
use tracker_domain::hint::HintCatalog;
use tracker_domain::id::{GameId, Identifier, ItemId, PackId};
use tracker_domain::item::{Counter, ItemDefinition, Mark, MarkValue, Progression, Step, Steps};
use tracker_domain::placement::Placement;

/// What reading a game needs to know about its pack.
pub struct GameContext<'a> {
    pub pack: &'a PackId,
    pub files: &'a PackFiles,
}

/// A list of game.yaml and where its values are drawn.
#[derive(Debug, Clone)]
struct ValueList {
    values: Vec<MarkValue>,
    show: Placement,
}

/// The value lists of a game (`lists:` in game.yaml), by name.
type Lists = BTreeMap<Identifier, ValueList>;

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
    // Read after the sheets: a list value may show an image.
    let lists_node: Option<&Node> = map.optional("lists");
    let hint_nodes: HintNodes<'_> = HintNodes {
        zones: map.optional("zones"),
        goals: map.optional("goals"),
        locations: map.optional("locations"),
        kinds: map.optional("hint_kinds"),
    };
    let hints: HintCatalog = read_hint_catalog(&hint_nodes, diagnostics);
    map.finish(diagnostics);

    // Sheets may be in any file, so every file is read before the items.
    let file_nodes: Vec<Node> = file_names
        .iter()
        .filter_map(|file_name| {
            let path: String = format!("games/{id}/{file_name}.yaml");
            load(&path, context.files, read_files, diagnostics)
        })
        .collect();
    let mut sheets: Sheets = Sheets::new();
    let mut item_nodes: Vec<&Node> = Vec::new();
    for file_node in &file_nodes {
        let Some(mut file_map) = MapReader::of(file_node, &file_node.position.file, diagnostics)
        else {
            continue;
        };
        if let Some(sheets_node) = file_map.optional("sheets") {
            read_sheets(
                sheets_node,
                context.pack,
                &game_id,
                context.files,
                &mut sheets,
                diagnostics,
            );
        }
        item_nodes.extend(file_map.optional("items"));
        file_map.finish(diagnostics);
    }
    let source: ImageSource<'_> = ImageSource {
        pack: context.pack,
        game: Some(&game_id),
        files: context.files,
        sheets: &sheets,
    };
    let lists: Lists = match lists_node {
        Some(value) => read_lists(value, &source, diagnostics),
        None => Lists::new(),
    };
    let mut items: Vec<ItemDefinition> = Vec::new();
    for items_node in item_nodes {
        items.extend(read_items(
            items_node,
            &game_id,
            &lists,
            &source,
            diagnostics,
        ));
    }
    report_duplicate_items(&items, diagnostics, &game_file);
    Some(Game {
        id: game_id,
        name: name?,
        items,
        hints,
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

/// `lists:` maps a name to a list of values, each written `forest` or
/// `{ id: forest, label: FOR, image: forest-mark }`, or to
/// `{ show, values }` to say where the values are drawn.
fn read_lists(node: &Node, source: &ImageSource<'_>, diagnostics: &mut Diagnostics) -> Lists {
    let mut lists: Lists = Lists::new();
    let Value::Map(entries) = &node.value else {
        diagnostics.error(
            &node.position,
            format!("`lists` must be a map of lists, not {}", node.value.kind()),
        );
        return lists;
    };
    for (key, value) in entries {
        let Some(name) = read::identifier_from(&key.text, &key.position, diagnostics) else {
            continue;
        };
        if let Some(list) = read_value_list(value, source, diagnostics) {
            lists.insert(name, list);
        }
    }
    lists
}

/// One list: its values, or `{ show, values }`.
fn read_value_list(
    node: &Node,
    source: &ImageSource<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<ValueList> {
    let Value::Map(_) = &node.value else {
        return Some(ValueList {
            values: read_mark_values(node, source, diagnostics)?,
            show: Placement::standard_mark(),
        });
    };
    let mut map: MapReader<'_> = MapReader::of(node, "a list", diagnostics)?;
    let show: Option<&Node> = map.optional("show");
    let values: Option<&Node> = map.required("values", diagnostics);
    map.finish(diagnostics);
    let show: Placement = match show {
        Some(show_node) => read_placement(show_node, Placement::standard_mark(), diagnostics)?,
        None => Placement::standard_mark(),
    };
    Some(ValueList {
        values: read_mark_values(values?, source, diagnostics)?,
        show,
    })
}

fn read_mark_values(
    node: &Node,
    source: &ImageSource<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Vec<MarkValue>> {
    let entries: &[Node] = read::list(node, diagnostics)?;
    let mut values: Vec<MarkValue> = Vec::new();
    for entry in entries {
        let value: Option<MarkValue> = match &entry.value {
            Value::Map(_) => {
                let mut map: MapReader<'_> = MapReader::of(entry, "a list value", diagnostics)?;
                let id: Option<Identifier> = map
                    .required("id", diagnostics)
                    .and_then(|value| read::identifier(value, diagnostics));
                let label: Option<String> = map
                    .optional("label")
                    .and_then(|value| read::text(value, diagnostics));
                let image: Option<Image> = map.optional("image").and_then(|value| {
                    let image_name: String = read::text(value, diagnostics)?;
                    find_item_image(&image_name, &value.position, source, diagnostics)
                });
                map.finish(diagnostics);
                // Without a label, the id is written, unless an image shows the value.
                id.map(|identifier| MarkValue {
                    label: match (label, &image) {
                        (Some(written), _) => written,
                        (None, Some(_)) => String::new(),
                        (None, None) => identifier.as_str().to_string(),
                    },
                    id: identifier,
                    image,
                })
            }
            Value::Null
            | Value::Boolean(_)
            | Value::Integer(_)
            | Value::Float(_)
            | Value::Text(_)
            | Value::List(_) => read::identifier(entry, diagnostics).map(|identifier| MarkValue {
                label: identifier.as_str().to_string(),
                id: identifier,
                image: None,
            }),
        };
        values.extend(value);
    }
    if values.is_empty() {
        diagnostics.error(
            &node.position,
            "a list of values cannot be empty".to_string(),
        );
        return None;
    }
    Some(values)
}

/// `marks:` maps a mark name to a list name of game.yaml, or to its values.
fn read_marks(
    node: &Node,
    lists: &Lists,
    source: &ImageSource<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Vec<Mark>> {
    let Value::Map(entries) = &node.value else {
        diagnostics.error(
            &node.position,
            format!("`marks` must be a map of marks, not {}", node.value.kind()),
        );
        return None;
    };
    let mut marks: Vec<Mark> = Vec::new();
    for (key, value) in entries {
        let name: Option<Identifier> = read::identifier_from(&key.text, &key.position, diagnostics);
        let list: Option<ValueList> = read_mark(value, lists, source, diagnostics);
        if let (Some(name), Some(list)) = (name, list) {
            match Mark::new(name, list.values) {
                Ok(mark) => marks.push(mark.shown_at(list.show)),
                Err(_) => diagnostics.error(&value.position, "a mark needs values".to_string()),
            }
        }
    }
    Some(marks)
}

/// One mark: a list name, its values, or `{ list, show }` / `{ values, show }`.
fn read_mark(
    node: &Node,
    lists: &Lists,
    source: &ImageSource<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<ValueList> {
    match &node.value {
        Value::Text(list_name) => find_list(list_name, node, lists, diagnostics),
        Value::Map(_) => {
            let mut map: MapReader<'_> = MapReader::of(node, "a mark", diagnostics)?;
            let list_node: Option<&Node> = map.optional("list");
            let values_node: Option<&Node> = map.optional("values");
            let show_node: Option<&Node> = map.optional("show");
            map.finish(diagnostics);
            let base: ValueList = match (list_node, values_node) {
                (Some(list), None) => {
                    let list_name: String = read::text(list, diagnostics)?;
                    find_list(&list_name, list, lists, diagnostics)?
                }
                (None, Some(values)) => ValueList {
                    values: read_mark_values(values, source, diagnostics)?,
                    show: Placement::standard_mark(),
                },
                (Some(list), Some(_)) => {
                    diagnostics.error(
                        &list.position,
                        "a mark has `list` or `values`, not both".to_string(),
                    );
                    return None;
                }
                (None, None) => {
                    diagnostics.error(
                        &node.position,
                        "a mark needs a `list` or its `values`".to_string(),
                    );
                    return None;
                }
            };
            let show: Placement = match show_node {
                Some(show) => read_placement(show, base.show, diagnostics)?,
                None => base.show,
            };
            Some(ValueList {
                values: base.values,
                show,
            })
        }
        Value::Null | Value::Boolean(_) | Value::Integer(_) | Value::Float(_) | Value::List(_) => {
            Some(ValueList {
                values: read_mark_values(node, source, diagnostics)?,
                show: Placement::standard_mark(),
            })
        }
    }
}

fn find_list(
    list_name: &str,
    node: &Node,
    lists: &Lists,
    diagnostics: &mut Diagnostics,
) -> Option<ValueList> {
    let found: Option<&ValueList> = Identifier::parse(list_name)
        .ok()
        .and_then(|identifier| lists.get(&identifier));
    if found.is_none() {
        let message: String = with_suggestion(
            format!("unknown list `{list_name}`: declare it under `lists:` in game.yaml"),
            list_name,
            lists.keys().map(Identifier::as_str),
        );
        diagnostics.error(&node.position, message);
    }
    found.cloned()
}

fn read_items(
    node: &Node,
    game: &GameId,
    lists: &Lists,
    source: &ImageSource<'_>,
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
        if let Some(item) = read_item(name, value, game, lists, source, diagnostics) {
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
    lists: &Lists,
    source: &ImageSource<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<ItemDefinition> {
    let id: ItemId = ItemId::new(game.clone(), name.clone());
    if let Value::Text(display_name) = &node.value {
        let image: Image = find_item_image(name.as_str(), &node.position, source, diagnostics)?;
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
    let image: Option<Image> = find_item_image(&image_name, &node.position, source, diagnostics);
    let steps_node: Option<&Node> = map.optional("steps");
    let counter_node: Option<&Node> = map.optional("counter");
    let default_node: Option<&Node> = map.optional("default");
    let marks: Option<Vec<Mark>> = match map.optional("marks") {
        Some(value) => read_marks(value, lists, source, diagnostics),
        None => Some(Vec::new()),
    };
    let text: Option<Placement> = match map.optional("text") {
        Some(value) => Some(read_placement(
            value,
            Placement::standard_text(),
            diagnostics,
        )?),
        None => None,
    };
    map.finish(diagnostics);

    if let (Some(steps), Some(_)) = (steps_node, counter_node) {
        diagnostics.error(
            &steps.position,
            "an item has `steps` or `counter`, not both".to_string(),
        );
        return None;
    }
    let display_name: String = display_name?;
    let image: Image = image?;
    let marks: Vec<Mark> = marks?;
    let progression: Progression = match (steps_node, counter_node) {
        (Some(steps), _) => Progression::Steps(read_steps(
            steps,
            &display_name,
            &image,
            source,
            diagnostics,
        )?),
        (None, Some(counter)) => Progression::Counter(read_counter(counter, &marks, diagnostics)?),
        (None, None) => Progression::Toggle,
    };
    let item: ItemDefinition = match ItemDefinition::new(id, display_name, image, progression)
        .with_text_at(text.unwrap_or(Placement::standard_text()))
        .with_marks(marks)
    {
        Ok(item) => item,
        Err(error) => {
            diagnostics.error(&node.position, error.to_string());
            return None;
        }
    };
    match default_node {
        Some(value) => apply_default(item, value, diagnostics),
        None => Some(item),
    }
}

fn read_steps(
    node: &Node,
    item_name: &str,
    item_image: &Image,
    source: &ImageSource<'_>,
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
        let image: Option<Image> = match map.optional("image") {
            Some(value) => read::text(value, diagnostics).and_then(|image_name| {
                find_item_image(&image_name, &value.position, source, diagnostics)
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

/// `counter: { max: 100 }`, or a maximum per value of a mark:
/// `max: { vanilla: 5, mq: 6 }`. `show_zero: true` keeps the counter lit,
/// with its number, at its minimum.
fn read_counter(node: &Node, marks: &[Mark], diagnostics: &mut Diagnostics) -> Option<Counter> {
    let mut map: MapReader<'_> = MapReader::of(node, "`counter`", diagnostics)?;
    let max_node: Option<&Node> = map.required("max", diagnostics);
    let min: Option<u32> = match map.optional("min") {
        Some(value) => read::unsigned(value, diagnostics),
        None => Some(0),
    };
    let step: Option<u32> = match map.optional("step") {
        Some(value) => read::unsigned(value, diagnostics),
        None => Some(1),
    };
    let show_zero: Option<bool> = match map.optional("show_zero") {
        Some(value) => read::boolean(value, diagnostics),
        None => Some(false),
    };
    map.finish(diagnostics);
    let max_node: &Node = max_node?;
    let counter = match &max_node.value {
        Value::Map(entries) => {
            let (mark, maxima): (usize, Vec<u32>) =
                maxima_by_mark(entries, &max_node.position, marks, diagnostics)?;
            Counter::with_max_by_mark(min?, mark, maxima, step?)
        }
        Value::Null
        | Value::Boolean(_)
        | Value::Integer(_)
        | Value::Float(_)
        | Value::Text(_)
        | Value::List(_) => {
            let max: u32 = read::unsigned(max_node, diagnostics)?;
            Counter::with_bounds(min?, max, step?)
        }
    };
    match counter {
        Ok(counter) if show_zero? => Some(counter.showing_min()),
        Ok(counter) => Some(counter),
        Err(error) => {
            diagnostics.error(&node.position, error.to_string());
            None
        }
    }
}

/// Finds the mark whose values are exactly the keys of `entries`, and the
/// maximum of each of its values, in the order of the mark.
fn maxima_by_mark(
    entries: &[(crate::yaml::Key, Node)],
    position: &Position,
    marks: &[Mark],
    diagnostics: &mut Diagnostics,
) -> Option<(usize, Vec<u32>)> {
    let keys: BTreeSet<&str> = entries.iter().map(|(key, _)| key.text.as_str()).collect();
    for (index, mark) in marks.iter().enumerate() {
        let values: BTreeSet<&str> = mark
            .values()
            .iter()
            .map(|value| value.id.as_str())
            .collect();
        if values != keys {
            continue;
        }
        let mut maxima: Vec<u32> = Vec::new();
        for value in mark.values() {
            let node: &Node = entries
                .iter()
                .find(|(key, _)| key.text == value.id.as_str())
                .map(|(_, node)| node)?;
            maxima.push(read::unsigned(node, diagnostics)?);
        }
        return Some((index, maxima));
    }
    diagnostics.error(
        position,
        "a maximum per value needs a mark with exactly these values".to_string(),
    );
    None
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

pub fn find_item_image(
    name: &str,
    position: &Position,
    source: &ImageSource<'_>,
    diagnostics: &mut Diagnostics,
) -> Option<Image> {
    match find_image(name, source) {
        Ok(image) => Some(image),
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
