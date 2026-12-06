//! Generates the Tauri context (configuration, icons, permissions) at build
//! time, and the list of the files of the official packs.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn main() -> io::Result<()> {
    write_official_pack_files()?;
    tauri_build::build();
    Ok(())
}

/// Writes `OFFICIAL_PACK_FILES`, every file of `packs/` relative to it. An
/// update installs over the old version without deleting its files, so the
/// app reads only the files of its own version (packs.rs).
fn write_official_pack_files() -> io::Result<()> {
    let packs: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packs");
    println!("cargo:rerun-if-changed={}", packs.display());
    let mut files: Vec<String> = Vec::new();
    list_files(&packs, &packs, &mut files)?;
    files.sort();
    let lines: String = files
        .iter()
        .map(|file| format!("    {file:?},\n"))
        .collect();
    let code: String = format!(
        "/// Every file of the official packs of this version.\npub const OFFICIAL_PACK_FILES: &[&str] = &[\n{lines}];\n"
    );
    let out: PathBuf = PathBuf::from(std::env::var("OUT_DIR").map_err(io::Error::other)?);
    fs::write(out.join("official_pack_files.rs"), code)
}

fn list_files(root: &Path, folder: &Path, files: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path: PathBuf = entry?.path();
        println!("cargo:rerun-if-changed={}", path.display());
        if path.is_dir() {
            list_files(root, &path, files)?;
        } else if let Ok(relative) = path.strip_prefix(root) {
            files.push(relative.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}
