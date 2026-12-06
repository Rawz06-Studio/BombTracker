//! Reads a pack folder from the disk, for native hosts: the command line tool
//! and the desktop app. The WebAssembly engine never uses it: its host hands
//! the files over.

use crate::files::PackFiles;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Every file of the pack folder `root`, with the content of its YAML files.
pub fn read_folder(root: &Path) -> io::Result<PackFiles> {
    let mut files: PackFiles = PackFiles::new();
    add_folder(root, root, &mut files)?;
    Ok(files)
}

fn add_folder(root: &Path, folder: &Path, files: &mut PackFiles) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path: PathBuf = entry?.path();
        if path.is_dir() {
            add_folder(root, &path, files)?;
            continue;
        }
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let relative: String = relative.to_string_lossy().replace('\\', "/");
        if relative.ends_with(".DS_Store") {
            continue;
        }
        if relative.ends_with(".yaml") {
            files.add_text(relative, fs::read_to_string(&path)?);
        } else {
            files.add_path(relative);
        }
    }
    Ok(())
}
