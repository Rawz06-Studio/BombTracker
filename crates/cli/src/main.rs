//! Command line tool: validate packs, write the JSON schemas, build the store.
//!
//! Layer 4 of the Clean Architecture (docs/03-rules.md §2.3). Used by pack
//! authors and by the CI of the store (docs/06-architecture.md §8).

mod index;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use tracker_pack::diagnostic::{Diagnostic, Severity};
use tracker_pack::disk::read_folder;
use tracker_pack::files::PackFiles;
use tracker_pack::pack::{PackReport, read_packs};

const USAGE: &str = "\
Usage:
  tracker validate <pack folder>...   Check packs and print every problem
  tracker schema <folder>             Write the JSON schemas of pack files
  tracker index <out folder> <pack folder>... [--with <pack folder>...]
                                      Build the pack store: index.json and the files
                                      of each pack; packs after --with are only read";

/// The JSON schemas, embedded so that the tool works anywhere.
const SCHEMAS: [(&str, &str); 7] = [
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
        "preset.schema.json",
        include_str!("../../../schemas/preset.schema.json"),
    ),
    (
        "theme.schema.json",
        include_str!("../../../schemas/theme.schema.json"),
    ),
    (
        "background.schema.json",
        include_str!("../../../schemas/background.schema.json"),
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
        Some("index") => index::run(rest).unwrap_or_else(|| {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }),
        Some(_) | None => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}

/// Validates the pack folders together, so that a pack finds the packs it
/// requires among them; fails if any of them has an error.
fn validate(folders: &[String]) -> ExitCode {
    let mut failed: bool = false;
    let mut read: Vec<(&String, PackFiles)> = Vec::new();
    for folder in folders {
        match read_folder(Path::new(folder)) {
            Ok(files) => read.push((folder, files)),
            Err(error) => {
                eprintln!("error: cannot read {folder}: {error}");
                failed = true;
            }
        }
    }
    let all: Vec<&PackFiles> = read.iter().map(|(_, files)| files).collect();
    let reports: Vec<PackReport> = read_packs(&all);
    for ((folder, files), report) in read.iter().zip(&reports) {
        for diagnostic in &report.diagnostics {
            println!("{}\n", diagnostic.with_source(files));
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
