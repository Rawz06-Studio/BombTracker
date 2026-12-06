//! Keeps the player's files after the app was renamed from RawZTracker to
//! BombTracker: the old folders move to their new names, once.

use std::fs;
use std::io;
use std::path::Path;

/// The app's own folder in `Documents`, holding packs and presets.
pub const DOCUMENTS_FOLDER: &str = "BombTracker";

/// The same folder before the renaming.
const OLD_DOCUMENTS_FOLDER: &str = "RawZTracker";

/// The application identifier before the renaming: the operating system
/// named the app's data folder after it.
const OLD_IDENTIFIER: &str = "fr.rawz06.rawztracker";

/// Moves the old data folder and the old `Documents` folder to their new
/// places, unless the new ones already exist.
pub fn move_old_folders(data: &Path, documents: &Path) -> Result<(), io::Error> {
    if let Some(parent) = data.parent() {
        move_if_new_is_missing(&parent.join(OLD_IDENTIFIER), data)?;
    }
    move_if_new_is_missing(
        &documents.join(OLD_DOCUMENTS_FOLDER),
        &documents.join(DOCUMENTS_FOLDER),
    )
}

fn move_if_new_is_missing(old: &Path, new: &Path) -> Result<(), io::Error> {
    if new.exists() || !old.is_dir() {
        return Ok(());
    }
    if let Some(parent) = new.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(old, new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn scratch(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("bombtracker-rename-{name}-{}", std::process::id()));
        let _ignored = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("scratch folder");
        folder
    }

    #[test]
    fn moves_the_old_folders() {
        let root = scratch("moves");
        let data = root.join("data").join("fr.rawz06.bombtracker");
        let documents = root.join("documents");
        fs::create_dir_all(root.join("data").join(OLD_IDENTIFIER)).expect("old data");
        fs::write(
            root.join("data").join(OLD_IDENTIFIER).join("recent.json"),
            "{}",
        )
        .expect("old file");
        fs::create_dir_all(documents.join(OLD_DOCUMENTS_FOLDER).join("packs")).expect("old packs");

        move_old_folders(&data, &documents).expect("move");

        assert!(data.join("recent.json").is_file());
        assert!(documents.join(DOCUMENTS_FOLDER).join("packs").is_dir());
        assert!(!documents.join(OLD_DOCUMENTS_FOLDER).exists());
        fs::remove_dir_all(root).expect("clean up");
    }

    #[test]
    fn keeps_the_new_folders_when_they_exist() {
        let root = scratch("keeps");
        let data = root.join("data").join("fr.rawz06.bombtracker");
        let documents = root.join("documents");
        fs::create_dir_all(root.join("data").join(OLD_IDENTIFIER)).expect("old data");
        fs::create_dir_all(&data).expect("new data");

        move_old_folders(&data, &documents).expect("move");

        assert!(root.join("data").join(OLD_IDENTIFIER).is_dir());
        fs::remove_dir_all(root).expect("clean up");
    }
}
