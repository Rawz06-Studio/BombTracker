//! Every official pack of the repository loads without error or warning
//! (docs/03-rules.md §4).

// Tests may stop on unexpected I/O errors (docs/03-rules.md §3).
#![allow(clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use tracker_pack::disk::read_folder;
use tracker_pack::files::PackFiles;
use tracker_pack::pack::{read_pack, read_packs};

fn packs_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs")
}

/// Every pack folder of the repository and its files.
fn official_packs() -> Vec<(PathBuf, PackFiles)> {
    fs::read_dir(packs_folder())
        .expect("the packs folder exists")
        .map(|entry| entry.expect("the folder entry is readable").path())
        .filter(|folder| folder.is_dir())
        .map(|folder| {
            let files: PackFiles = read_folder(&folder).expect("the pack folder is readable");
            (folder, files)
        })
        .collect()
}

#[test]
fn every_official_pack_loads_without_any_diagnostic() {
    let packs: Vec<(PathBuf, PackFiles)> = official_packs();
    let all: Vec<&PackFiles> = packs.iter().map(|(_, files)| files).collect();

    // Together, so that a pack finds the packs it requires.
    let reports = read_packs(&all);

    for ((folder, _), report) in packs.iter().zip(&reports) {
        let messages: Vec<String> = report
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.to_string())
            .collect();
        assert_eq!(messages, Vec::<String>::new(), "pack {folder:?}");
        assert!(report.pack.is_some(), "pack {folder:?}");
    }
    assert!(packs.len() >= 2, "the oot and oot-compact packs are there");
}

#[test]
fn the_compact_pack_needs_the_oot_pack() {
    let files: PackFiles =
        read_folder(&packs_folder().join("oot-compact")).expect("the pack folder is readable");

    let report = read_pack(&files);

    assert!(report.pack.is_none());
    assert!(
        report
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.to_string().contains("needs the pack `oot`"))
    );
}

/// The names of the layouts each preset of a pack shows, by preset name.
fn preset_layouts(folder: &str) -> Vec<(String, Vec<String>)> {
    let files: PackFiles =
        read_folder(&packs_folder().join(folder)).expect("the pack folder is readable");
    let pack = read_pack(&files).pack.expect("the pack loads");
    pack.presets
        .iter()
        .map(|preset| {
            let layouts: Vec<String> = preset
                .composition
                .layouts()
                .iter()
                .map(|layout| layout.name().as_str().to_string())
                .collect();
            (preset.id.name().as_str().to_string(), layouts)
        })
        .collect()
}

#[test]
fn the_oot_pack_offers_oot64_alone_and_with_keys_and_hints() {
    let presets: Vec<(String, Vec<String>)> = preset_layouts("oot");

    assert_eq!(
        presets,
        vec![
            ("oot64".to_string(), vec!["oot64".to_string()]),
            (
                "oot64-keys-hints".to_string(),
                vec!["oot64".to_string(), "keys".to_string(), "hints".to_string()]
            ),
        ]
    );
}
