//! `tracker index`: builds the pack store from the registry's packs
//! (docs/06-architecture.md §8). Writes `index.json` and a copy of each
//! pack's files under `packs/<id>/<version>/`, so that a published version
//! never changes.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use tracker_pack::diagnostic::Severity;
use tracker_pack::disk::read_folder;
use tracker_pack::files::PackFiles;
use tracker_pack::pack::{LoadedPack, PackReport, read_packs};
use tracker_protocol::store::{STORE_INDEX_FORMAT, StoreIndex, StorePack, StoreRequirement};

/// The arguments: where to write, the packs of the store, and the packs they
/// may need without being in the store (the app's own, after `--with`).
struct IndexArguments<'a> {
    out: &'a Path,
    store: Vec<&'a String>,
    with: Vec<&'a String>,
}

fn arguments(rest: &[String]) -> Option<IndexArguments<'_>> {
    let (out, folders) = rest.split_first()?;
    let split: usize = folders
        .iter()
        .position(|folder| folder == "--with")
        .unwrap_or(folders.len());
    let store: Vec<&String> = folders.get(..split)?.iter().collect();
    let with: Vec<&String> = folders.get(split + 1..).unwrap_or(&[]).iter().collect();
    if store.is_empty() {
        return None;
    }
    Some(IndexArguments {
        out: Path::new(out),
        store,
        with,
    })
}

/// Runs the command; `None` when the arguments are wrong.
pub fn run(rest: &[String]) -> Option<ExitCode> {
    let parsed: IndexArguments<'_> = arguments(rest)?;
    Some(match build(&parsed) {
        Ok(count) => {
            println!(
                "{}: {count} pack(s)",
                parsed.out.join("index.json").display()
            );
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    })
}

fn build(parsed: &IndexArguments<'_>) -> Result<usize, String> {
    let mut read: Vec<PackFiles> = Vec::new();
    for folder in parsed.store.iter().chain(&parsed.with) {
        let files: PackFiles = read_folder(Path::new(folder))
            .map_err(|error| format!("cannot read {folder}: {error}"))?;
        read.push(files);
    }
    let all: Vec<&PackFiles> = read.iter().collect();
    let reports: Vec<PackReport> = read_packs(&all);
    let mut packs: Vec<StorePack> = Vec::new();
    for ((folder, files), report) in parsed.store.iter().zip(&read).zip(&reports) {
        let pack: &LoadedPack = report.pack.as_ref().ok_or_else(|| {
            let errors: usize = report
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == Severity::Error)
                .count();
            format!("{folder} has {errors} error(s): run `tracker validate` to see them")
        })?;
        if packs.iter().any(|known| known.id == pack.id.as_str()) {
            return Err(format!("two packs are called {}", pack.id.as_str()));
        }
        let entry: StorePack = store_pack(pack, files);
        copy_files(Path::new(folder), &parsed.out.join(&entry.folder), files)?;
        packs.push(entry);
    }
    packs.sort_by(|left, right| left.id.cmp(&right.id));
    let count: usize = packs.len();
    let index: StoreIndex = StoreIndex {
        format: STORE_INDEX_FORMAT,
        packs,
    };
    let text: String = serde_json::to_string_pretty(&index)
        .map_err(|error| format!("cannot write the index: {error}"))?;
    let path: PathBuf = parsed.out.join("index.json");
    fs::write(&path, text).map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(count)
}

fn store_pack(pack: &LoadedPack, files: &PackFiles) -> StorePack {
    let id: &str = pack.id.as_str();
    StorePack {
        id: id.to_string(),
        name: pack.name.clone(),
        version: pack.version.clone(),
        tracker: pack.tracker.clone(),
        authors: pack.authors.clone(),
        description: pack.description.clone(),
        games: pack.games.iter().map(|game| game.name.clone()).collect(),
        requires: pack
            .requires
            .iter()
            .map(|requirement| StoreRequirement {
                pack: requirement.pack.as_str().to_string(),
                version: requirement.written.clone(),
            })
            .collect(),
        illustration: pack
            .illustration
            .as_ref()
            .map(|image| image.asset.path().to_string()),
        folder: format!("packs/{id}/{}/", pack.version),
        files: files.paths().map(str::to_string).collect(),
    }
}

fn copy_files(from: &Path, to: &Path, files: &PackFiles) -> Result<(), String> {
    for path in files.paths() {
        let target: PathBuf = to.join(path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        fs::copy(from.join(path), &target)
            .map_err(|error| format!("cannot copy {path}: {error}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[&str]) -> Vec<String> {
        list.iter().map(|word| word.to_string()).collect()
    }

    #[test]
    fn packs_after_with_are_only_read() {
        let rest: Vec<String> = words(&["site", "registry/a", "registry/b", "--with", "oot"]);
        let parsed: IndexArguments<'_> = arguments(&rest).unwrap();
        assert_eq!(parsed.out, Path::new("site"));
        assert_eq!(parsed.store, vec!["registry/a", "registry/b"]);
        assert_eq!(parsed.with, vec!["oot"]);
    }

    #[test]
    fn an_index_needs_at_least_one_pack() {
        assert!(arguments(&words(&["site"])).is_none());
        assert!(arguments(&words(&["site", "--with", "oot"])).is_none());
    }

    /// A small pack that needs `oot`, written in a temporary folder.
    fn write_mini_pack(folder: &Path) {
        let _cleaned = fs::remove_dir_all(folder);
        fs::create_dir_all(folder.join("layouts")).unwrap();
        fs::write(
            folder.join("pack.yaml"),
            "id: mini\nname: Mini\nversion: 1.0.0\ntracker: \"0.1\"\nrequires:\n  oot: \">= 0.2\"\nlayouts: [mini]\n",
        )
        .unwrap();
        fs::write(
            folder.join("layouts/mini.yaml"),
            "name: Mini\ngame: oot\ncontent:\n  - row: [bow]\n",
        )
        .unwrap();
    }

    #[test]
    fn a_pack_and_the_packs_it_needs_make_a_store() {
        let temp: PathBuf = std::env::temp_dir().join("bombtracker-index-test");
        let out: PathBuf = temp.join("site");
        let mini_folder: PathBuf = temp.join("mini");
        let _cleaned = fs::remove_dir_all(&out);
        write_mini_pack(&mini_folder);
        let oot_folder: PathBuf =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../wasm/tests/fixtures/oot");
        let mini: String = mini_folder.to_string_lossy().to_string();
        let oot: String = oot_folder.to_string_lossy().to_string();
        let parsed: IndexArguments<'_> = IndexArguments {
            out: &out,
            store: vec![&mini],
            with: vec![&oot],
        };
        assert_eq!(build(&parsed), Ok(1));
        let index: StoreIndex =
            serde_json::from_str(&fs::read_to_string(out.join("index.json")).unwrap()).unwrap();
        let pack: &StorePack = &index.packs[0];
        assert_eq!(pack.id, "mini");
        assert_eq!(pack.requires[0].pack, "oot");
        assert!(out.join(&pack.folder).join("pack.yaml").is_file());
        assert!(pack.files.contains(&"pack.yaml".to_string()));
    }
}
