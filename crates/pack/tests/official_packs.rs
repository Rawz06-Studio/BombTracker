//! Every official pack of the repository loads without error or warning
//! (docs/03-rules.md §4).

// Tests may stop on unexpected I/O errors (docs/03-rules.md §3).
#![allow(clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use tracker_pack::disk::read_folder;
use tracker_pack::files::PackFiles;
use tracker_pack::pack::read_pack;

fn packs_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs")
}

#[test]
fn every_official_pack_loads_without_any_diagnostic() {
    let mut pack_count: usize = 0;
    for entry in fs::read_dir(packs_folder()).expect("the packs folder exists") {
        let folder: PathBuf = entry.expect("the folder entry is readable").path();
        if !folder.is_dir() {
            continue;
        }
        let files: PackFiles = read_folder(&folder).expect("the pack folder is readable");

        let report = read_pack(&files);

        let messages: Vec<String> = report
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.to_string())
            .collect();
        assert_eq!(messages, Vec::<String>::new(), "pack {folder:?}");
        assert!(report.pack.is_some(), "pack {folder:?}");
        pack_count += 1;
    }
    assert!(pack_count >= 1, "no official pack found");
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
fn the_oot_pack_has_a_standard_and_a_keysanity_preset() {
    let presets: Vec<(String, Vec<String>)> = preset_layouts("oot-standard");

    let names: Vec<&str> = presets.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, vec!["standard", "keysanity", "hints"]);
    let keysanity: &Vec<String> = &presets[1].1;
    assert_eq!(keysanity, &vec!["oot64", "keys", "notes"]);
}
