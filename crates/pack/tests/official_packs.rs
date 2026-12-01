//! Every official pack of the repository loads without error or warning
//! (docs/03-rules.md §4).

// Tests may stop on unexpected I/O errors (docs/03-rules.md §3).
#![allow(clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use tracker_pack::files::PackFiles;
use tracker_pack::pack::read_pack;

fn packs_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs")
}

/// Reads a pack folder the way a host does.
fn read_folder(root: &Path, folder: &Path, files: &mut PackFiles) {
    for entry in fs::read_dir(folder).expect("the pack folder is readable") {
        let path: PathBuf = entry.expect("the folder entry is readable").path();
        if path.is_dir() {
            read_folder(root, &path, files);
            continue;
        }
        let relative: String = path
            .strip_prefix(root)
            .expect("the file is inside the pack")
            .to_string_lossy()
            .replace('\\', "/");
        if relative.ends_with(".yaml") {
            let content: String = fs::read_to_string(&path).expect("the YAML file is readable");
            files.add_text(relative, content);
        } else {
            files.add_path(relative);
        }
    }
}

#[test]
fn every_official_pack_loads_without_any_diagnostic() {
    let mut pack_count: usize = 0;
    for entry in fs::read_dir(packs_folder()).expect("the packs folder exists") {
        let folder: PathBuf = entry.expect("the folder entry is readable").path();
        if !folder.is_dir() {
            continue;
        }
        let mut files = PackFiles::new();
        read_folder(&folder, &folder, &mut files);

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
