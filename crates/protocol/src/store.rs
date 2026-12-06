//! `index.json`, the list of the pack store (docs/06-architecture.md §8).
//! The CI of the registry writes it with `tracker index`; the app reads it.

use serde::{Deserialize, Serialize};

/// The version of the index format. Increase it when an older app could not
/// read the index any more.
pub const STORE_INDEX_FORMAT: u32 = 1;

/// The whole store.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreIndex {
    pub format: u32,
    pub packs: Vec<StorePack>,
}

/// A pack of the store, in its latest version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorePack {
    pub id: String,
    pub name: String,
    /// `x.y.z` (docs/03-rules.md §7.2).
    pub version: String,
    /// The tracker version it was written for, `x.y`.
    pub tracker: String,
    pub authors: Vec<String>,
    pub description: Option<String>,
    /// The names of the games it describes.
    pub games: Vec<String>,
    pub requires: Vec<StoreRequirement>,
    /// The illustration's file, relative to `folder`.
    pub illustration: Option<String>,
    /// Where its files are, relative to the index: `packs/<id>/<version>/`.
    pub folder: String,
    /// Every file of the pack, relative to `folder`.
    pub files: Vec<String>,
}

/// A pack another pack needs, as `pack.yaml` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreRequirement {
    pub pack: String,
    /// Such as `>= 0.2`.
    pub version: String,
}

/// Why an index cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreIndexError {
    /// Not the JSON of an index.
    Unreadable(String),
    /// Written for a newer app.
    NewerFormat(u32),
}

impl std::fmt::Display for StoreIndexError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreIndexError::Unreadable(reason) => {
                write!(formatter, "The store's list cannot be read: {reason}")
            }
            StoreIndexError::NewerFormat(format) => write!(
                formatter,
                "The store needs a newer BombTracker (store format {format}): update the app."
            ),
        }
    }
}

/// Reads `index.json`.
pub fn read_index(text: &str) -> Result<StoreIndex, StoreIndexError> {
    let index: StoreIndex = serde_json::from_str(text)
        .map_err(|error| StoreIndexError::Unreadable(error.to_string()))?;
    if index.format > STORE_INDEX_FORMAT {
        return Err(StoreIndexError::NewerFormat(index.format));
    }
    Ok(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_store_is_read() {
        let index: StoreIndex = read_index(r#"{"format":1,"packs":[]}"#).unwrap();
        assert!(index.packs.is_empty());
    }

    #[test]
    fn a_newer_format_asks_for_a_newer_app() {
        assert_eq!(
            read_index(r#"{"format":99,"packs":[]}"#),
            Err(StoreIndexError::NewerFormat(99))
        );
    }

    #[test]
    fn html_is_not_an_index() {
        assert!(matches!(
            read_index("<html>"),
            Err(StoreIndexError::Unreadable(_))
        ));
    }
}
