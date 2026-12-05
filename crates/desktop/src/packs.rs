//! The pack folders of the desktop app, and the commands that read them.

use serde::Serialize;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use tracker_pack::disk::read_folder;
use tracker_pack::files::PackFiles;

/// Where packs come from. A user pack replaces an official pack of the same
/// name, so that an author can edit a copy of an official pack.
pub struct PackFolders {
    /// The packs shipped with the app.
    pub official: PathBuf,
    /// `Documents/BombTracker/packs`, where players add their own packs.
    pub user: PathBuf,
}

/// A pack the web app can open.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackEntry {
    pub id: String,
    /// The absolute folder of the pack, to turn its files into URLs.
    pub root: String,
    /// `official` or `user`.
    pub source: String,
}

/// The files of a pack, in the shape the engine expects (`PackFilesInput`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackFilesOutput {
    pub paths: Vec<String>,
    pub texts: Vec<TextFileOutput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFileOutput {
    pub path: String,
    pub content: String,
}

/// The file manager of each system: Finder, Explorer, or the default of the
/// Linux desktop.
const FILE_MANAGER: &str = if cfg!(target_os = "macos") {
    "open"
} else if cfg!(target_os = "windows") {
    "explorer"
} else {
    "xdg-open"
};

/// Shows `folder` in the system's file manager, creating it if needed.
pub fn open_in_file_manager(folder: &Path) -> Result<(), String> {
    fs::create_dir_all(folder)
        .map_err(|error| format!("cannot create {}: {error}", folder.display()))?;
    Command::new(FILE_MANAGER)
        .arg(folder)
        .spawn()
        .map(|_child| ())
        .map_err(|error| format!("cannot open {}: {error}", folder.display()))
}

impl PackFolders {
    /// Every pack, user packs replacing official packs of the same name.
    pub fn list(&self) -> Vec<PackEntry> {
        let mut entries: Vec<PackEntry> = packs_in(&self.official, "official");
        for user_pack in packs_in(&self.user, "user") {
            entries.retain(|entry| entry.id != user_pack.id);
            entries.push(user_pack);
        }
        entries.sort_by(|left, right| left.id.cmp(&right.id));
        entries
    }

    /// The files of the pack called `id`.
    pub fn read(&self, id: &str) -> Result<PackFilesOutput, String> {
        let entry: PackEntry = self
            .list()
            .into_iter()
            .find(|entry| entry.id == id)
            .ok_or_else(|| format!("no pack called {id}"))?;
        let files: PackFiles = read_folder(Path::new(&entry.root))
            .map_err(|error| format!("cannot read the pack {id}: {error}"))?;
        Ok(PackFilesOutput {
            paths: files.paths().map(str::to_string).collect(),
            texts: files
                .texts()
                .map(|(path, content)| TextFileOutput {
                    path: path.to_string(),
                    content: content.to_string(),
                })
                .collect(),
        })
    }

    /// The file `path` of the pack `id`, if it exists and stays inside the
    /// pack folder: `..` and absolute paths are refused.
    pub fn file(&self, id: &str, path: &str) -> Option<PathBuf> {
        let relative: &Path = Path::new(path);
        let stays_inside: bool = relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
        if !stays_inside {
            return None;
        }
        let entry: PackEntry = self.list().into_iter().find(|entry| entry.id == id)?;
        let file: PathBuf = Path::new(&entry.root).join(relative);
        file.is_file().then_some(file)
    }

    /// The pack a changed file belongs to, if it is inside one of the folders.
    pub fn pack_of(&self, path: &Path) -> Option<String> {
        for folder in [&self.user, &self.official] {
            if let Ok(relative) = path.strip_prefix(folder) {
                let first = relative.components().next()?;
                return Some(first.as_os_str().to_string_lossy().to_string());
            }
        }
        None
    }
}

/// The pack folders directly inside `folder`: those with a `pack.yaml`.
fn packs_in(folder: &Path, source: &str) -> Vec<PackEntry> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.join("pack.yaml").is_file())
        .filter_map(|path| {
            let id: String = path.file_name()?.to_string_lossy().to_string();
            Some(PackEntry {
                id,
                root: path.to_string_lossy().to_string(),
                source: source.to_string(),
            })
        })
        .collect()
}
