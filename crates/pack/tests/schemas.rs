//! The JSON schemas of schemas/ accept every file of the oot pack (its frozen
//! copy in the test fixtures), so that the editor never underlines a valid
//! pack (docs/05-format-packs.md §9).

// Tests may stop on unexpected I/O errors (docs/03-rules.md §3).
#![allow(clippy::expect_used)]

use serde_json::{Map, Number, Value as Json};
use std::fs;
use std::path::{Path, PathBuf};
use tracker_pack::yaml::{self, Node, Value};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn to_json(node: &Node) -> Json {
    match &node.value {
        Value::Null => Json::Null,
        Value::Boolean(boolean) => Json::Bool(*boolean),
        Value::Integer(number) => Json::Number(Number::from(*number)),
        Value::Float(number) => Number::from_f64(*number).map_or(Json::Null, Json::Number),
        Value::Text(text) => Json::String(text.clone()),
        Value::List(items) => Json::Array(items.iter().map(to_json).collect()),
        Value::Map(entries) => {
            let mut map: Map<String, Json> = Map::new();
            for (key, value) in entries {
                map.insert(key.text.clone(), to_json(value));
            }
            Json::Object(map)
        }
    }
}

/// The schema a pack file follows, from where it is in the pack.
fn schema_for(relative: &str) -> &'static str {
    if relative == "pack.yaml" {
        "pack.schema.json"
    } else if relative.starts_with("layouts/") {
        "layout.schema.json"
    } else if relative.starts_with("presets/") {
        "preset.schema.json"
    } else if relative.starts_with("themes/") {
        "theme.schema.json"
    } else if relative.starts_with("backgrounds/") {
        "background.schema.json"
    } else if relative.ends_with("/game.yaml") {
        "game.schema.json"
    } else {
        "game-file.schema.json"
    }
}

fn yaml_files(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("the folder is readable") {
        let path: PathBuf = entry.expect("the entry is readable").path();
        if path.is_dir() {
            yaml_files(&path, out);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "yaml")
        {
            out.push(path);
        }
    }
}

#[test]
fn every_file_of_the_oot_pack_follows_its_schema() {
    let mut checked: usize = 0;
    for pack in
        fs::read_dir(root().join("crates/wasm/tests/fixtures")).expect("the fixtures folder exists")
    {
        let pack_folder: PathBuf = pack.expect("the entry is readable").path();
        if !pack_folder.is_dir() {
            continue;
        }
        let mut files: Vec<PathBuf> = Vec::new();
        yaml_files(&pack_folder, &mut files);
        for file in files {
            let relative: String = file
                .strip_prefix(&pack_folder)
                .expect("the file is in the pack")
                .to_string_lossy()
                .replace('\\', "/");
            let schema_text: String =
                fs::read_to_string(root().join("schemas").join(schema_for(&relative)))
                    .expect("the schema exists");
            let schema: Json = serde_json::from_str(&schema_text).expect("the schema is JSON");
            let validator = jsonschema::validator_for(&schema).expect("the schema is valid");
            let text: String = fs::read_to_string(&file).expect("the file is readable");
            let node: Node = yaml::parse(&relative, &text).expect("the file is valid YAML");
            let errors: Vec<String> = validator
                .iter_errors(&to_json(&node))
                .map(|error| format!("{}: {error}", error.instance_path()))
                .collect();
            assert_eq!(errors, Vec::<String>::new(), "{relative}");
            checked += 1;
        }
    }
    assert!(checked > 0, "no pack file found");
}
