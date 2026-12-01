//! The files of a pack, as the host hands them over.

use std::collections::{BTreeMap, BTreeSet};

/// Every file of a pack folder, with the content of its YAML files.
///
/// Paths are relative to the pack folder and use `/`, such as
/// `games/oot/items.yaml`. The host reads the files; this crate never does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackFiles {
    texts: BTreeMap<String, String>,
    paths: BTreeSet<String>,
}

impl PackFiles {
    pub fn new() -> PackFiles {
        PackFiles {
            texts: BTreeMap::new(),
            paths: BTreeSet::new(),
        }
    }

    /// Adds a file that is only displayed, such as an image.
    pub fn add_path(&mut self, path: String) {
        self.paths.insert(path);
    }

    /// Adds a file that is read, such as a YAML file.
    pub fn add_text(&mut self, path: String, content: String) {
        self.paths.insert(path.clone());
        self.texts.insert(path, content);
    }

    pub fn text(&self, path: &str) -> Option<&str> {
        self.texts.get(path).map(String::as_str)
    }

    pub fn contains(&self, path: &str) -> bool {
        self.paths.contains(path)
    }

    /// Every file of the pack.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.paths.iter().map(String::as_str)
    }

    /// The YAML files and their content.
    pub fn texts(&self) -> impl Iterator<Item = (&str, &str)> {
        self.texts
            .iter()
            .map(|(path, content)| (path.as_str(), content.as_str()))
    }

    /// The YAML files, for the "never used" warnings.
    pub fn text_paths(&self) -> impl Iterator<Item = &str> {
        self.texts.keys().map(String::as_str)
    }
}
