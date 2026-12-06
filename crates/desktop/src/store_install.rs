//! Installs and uninstalls the packs of the store in
//! `Documents/BombTracker/packs` (docs/06-architecture.md §8). The web app
//! downloads and checks the files; this module only writes them, first in a
//! staging folder, then moves the whole pack in place, so that the watcher
//! never sees half a pack.

use std::fs;
use std::path::{Component, Path, PathBuf};

pub struct Installer {
    /// `Documents/BombTracker/.store`: packs being downloaded.
    pub staging: PathBuf,
    /// `Documents/BombTracker/packs`.
    pub user: PathBuf,
}

/// `path` as a path inside a pack folder; refused if it could leave it.
fn inside(path: &str) -> Result<PathBuf, String> {
    let relative: &Path = Path::new(path);
    let plain: bool = !path.is_empty()
        && !path.contains('\\')
        && relative
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
    if plain {
        Ok(relative.to_path_buf())
    } else {
        Err(format!("`{path}` is not a file of a pack."))
    }
}

/// A pack id as a single folder name: `kebab-case` only.
fn pack_folder(id: &str) -> Result<&str, String> {
    let plain: bool = !id.is_empty()
        && id
            .chars()
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-');
    if plain {
        Ok(id)
    } else {
        Err(format!("`{id}` is not a pack name."))
    }
}

/// Reads `%XX` escapes, as `encodeURIComponent` writes them.
pub fn percent_decoded(text: &str) -> Result<String, String> {
    let bytes: &[u8] = text.as_bytes();
    let mut decoded: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut index: usize = 0;
    while let Some(&byte) = bytes.get(index) {
        if byte == b'%' {
            let hex: &str = text
                .get(index + 1..index + 3)
                .ok_or_else(|| format!("`{text}` ends in the middle of an escape."))?;
            let value: u8 = u8::from_str_radix(hex, 16)
                .map_err(|_bad| format!("`%{hex}` is not an escape."))?;
            decoded.push(value);
            index += 3;
        } else {
            decoded.push(byte);
            index += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_bad| format!("`{text}` is not UTF-8."))
}

impl Installer {
    /// Starts a download: an earlier, unfinished one is thrown away.
    pub fn begin(&self, id: &str) -> Result<(), String> {
        let staged: PathBuf = self.staging.join(pack_folder(id)?);
        if staged.exists() {
            fs::remove_dir_all(&staged)
                .map_err(|error| format!("cannot clear {}: {error}", staged.display()))?;
        }
        Ok(())
    }

    pub fn write(&self, id: &str, path: &str, content: &[u8]) -> Result<(), String> {
        let target: PathBuf = self.staging.join(pack_folder(id)?).join(inside(path)?);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
        }
        fs::write(&target, content).map_err(|error| format!("cannot write {path}: {error}"))
    }

    /// Puts the downloaded pack in place of the installed one, if any.
    pub fn finish(&self, id: &str) -> Result<(), String> {
        let folder: &str = pack_folder(id)?;
        let staged: PathBuf = self.staging.join(folder);
        let target: PathBuf = self.user.join(folder);
        if target.exists() {
            fs::remove_dir_all(&target)
                .map_err(|error| format!("cannot replace {}: {error}", target.display()))?;
        }
        fs::create_dir_all(&self.user)
            .map_err(|error| format!("cannot create {}: {error}", self.user.display()))?;
        fs::rename(&staged, &target).map_err(|error| format!("cannot install {folder}: {error}"))
    }

    pub fn uninstall(&self, id: &str) -> Result<(), String> {
        let target: PathBuf = self.user.join(pack_folder(id)?);
        fs::remove_dir_all(&target)
            .map_err(|error| format!("cannot remove {}: {error}", target.display()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_cannot_leave_its_pack() {
        assert!(inside("images/link.png").is_ok());
        assert!(inside("../secret").is_err());
        assert!(inside("/etc/passwd").is_err());
        assert!(inside("images\\..\\..\\x").is_err());
        assert!(inside("").is_err());
    }

    #[test]
    fn a_pack_name_is_one_plain_folder() {
        assert!(pack_folder("oot-compact").is_ok());
        assert!(pack_folder("..").is_err());
        assert!(pack_folder("a/b").is_err());
    }

    #[test]
    fn escapes_are_read() {
        assert_eq!(
            percent_decoded("images/%C3%A9p%C3%A9e%20bleue.png").unwrap(),
            "images/épée bleue.png"
        );
        assert!(percent_decoded("bad%2").is_err());
    }

    #[test]
    fn a_pack_is_installed_then_uninstalled() {
        let root: PathBuf = std::env::temp_dir().join("bombtracker-install-test");
        let _cleaned = fs::remove_dir_all(&root);
        let installer: Installer = Installer {
            staging: root.join(".store"),
            user: root.join("packs"),
        };
        installer.begin("demo").unwrap();
        installer.write("demo", "pack.yaml", b"id: demo").unwrap();
        installer.write("demo", "images/a.png", &[1, 2, 3]).unwrap();
        installer.finish("demo").unwrap();
        assert!(root.join("packs/demo/images/a.png").is_file());
        assert!(!root.join(".store/demo").exists());
        installer.uninstall("demo").unwrap();
        assert!(!root.join("packs/demo").exists());
    }
}
