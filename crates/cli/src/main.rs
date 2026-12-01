//! Command line tool: validate packs, write the JSON schemas.
//!
//! Layer 4 of the Clean Architecture (docs/03-rules.md §2.3). Used by pack
//! authors and by the CI of the store (docs/06-architecture.md §8).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use tracker_pack::diagnostic::{Diagnostic, Severity};
use tracker_pack::files::PackFiles;
use tracker_pack::pack::{PackReport, read_pack};

const USAGE: &str = "\
Usage:
  tracker validate <pack folder>...   Check packs and print every problem
  tracker schema <folder>             Write the JSON schemas of pack files";

/// The JSON schemas, embedded so that the tool works anywhere.
const SCHEMAS: [(&str, &str); 5] = [
    (
        "pack.schema.json",
        include_str!("../../../schemas/pack.schema.json"),
    ),
    (
        "game.schema.json",
        include_str!("../../../schemas/game.schema.json"),
    ),
    (
        "game-file.schema.json",
        include_str!("../../../schemas/game-file.schema.json"),
    ),
    (
        "layout.schema.json",
        include_str!("../../../schemas/layout.schema.json"),
    ),
    (
        "theme.schema.json",
        include_str!("../../../schemas/theme.schema.json"),
    ),
];

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (command, rest): (Option<&str>, &[String]) = match arguments.split_first() {
        Some((first, rest)) => (Some(first.as_str()), rest),
        None => (None, &[]),
    };
    match command {
        Some("validate") if !rest.is_empty() => validate(rest),
        Some("schema") if rest.len() == 1 => write_schemas(rest),
        Some(_) | None => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// Validates each pack folder; fails if any of them has an error.
fn validate(folders: &[String]) -> ExitCode {
    let mut failed: bool = false;
    for folder in folders {
        let root: PathBuf = PathBuf::from(folder);
        let mut files: PackFiles = PackFiles::new();
        if let Err(error) = read_folder(&root, &root, &mut files) {
            eprintln!("error: cannot read {folder}: {error}");
            failed = true;
            continue;
        }
        let report: PackReport = read_pack(&files);
        for diagnostic in &report.diagnostics {
            println!("{}\n", diagnostic.with_source(&files));
        }
        let errors: usize = count(&report.diagnostics, Severity::Error);
        let warnings: usize = count(&report.diagnostics, Severity::Warning);
        println!("{folder}: {errors} error(s), {warnings} warning(s)");
        failed = failed || errors > 0;
    }
    if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn count(diagnostics: &[Diagnostic], severity: Severity) -> usize {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == severity)
        .count()
}

/// Reads a pack folder the way the desktop host does.
fn read_folder(root: &Path, folder: &Path, files: &mut PackFiles) -> std::io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let path: PathBuf = entry?.path();
        if path.is_dir() {
            read_folder(root, &path, files)?;
            continue;
        }
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        let relative: String = relative.to_string_lossy().replace('\\', "/");
        if relative.ends_with(".yaml") {
            files.add_text(relative, fs::read_to_string(&path)?);
        } else if !relative.ends_with(".DS_Store") {
            files.add_path(relative);
        }
    }
    Ok(())
}

fn write_schemas(arguments: &[String]) -> ExitCode {
    let Some(folder) = arguments.first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let folder: &Path = Path::new(folder);
    if let Err(error) = fs::create_dir_all(folder) {
        eprintln!("error: cannot create {}: {error}", folder.display());
        return ExitCode::FAILURE;
    }
    for (name, content) in SCHEMAS {
        let path: PathBuf = folder.join(name);
        if let Err(error) = fs::write(&path, content) {
            eprintln!("error: cannot write {}: {error}", path.display());
            return ExitCode::FAILURE;
        }
        println!("{}", path.display());
    }
    ExitCode::SUCCESS
}
