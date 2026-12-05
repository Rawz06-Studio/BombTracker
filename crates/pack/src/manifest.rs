//! `pack.yaml`, the manifest and root of the loading tree (docs/05-format-packs.md §3).

use crate::diagnostic::{Diagnostics, Position};
use crate::read::{self, MapReader};
use crate::yaml::{Node, Value};
use tracker_domain::id::{Identifier, PackId};

/// The manifest file name, at the root of every pack.
pub const MANIFEST_FILE: &str = "pack.yaml";

/// What `pack.yaml` declares.
#[derive(Debug, Clone, PartialEq)]
pub struct Manifest {
    pub id: PackId,
    pub name: String,
    /// The pack's own version, `x.y.z` (docs/03-rules.md §7.2).
    pub version: String,
    /// The tracker version the pack targets, `x.y` (docs/03-rules.md §7.2).
    pub tracker: String,
    pub authors: Vec<String>,
    pub description: Option<String>,
    pub games: Vec<Identifier>,
    pub layouts: Vec<Identifier>,
    pub presets: Vec<Identifier>,
    /// The packs this one needs, such as the pack of its game.
    pub requires: Vec<Requirement>,
    /// The name of the image of `images/` shown on the home screen, as
    /// written, to be found once the pack's files are known.
    pub illustration: Option<Node>,
}

/// A pack another pack needs, and its lowest version (docs/05-format-packs.md §3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    pub pack: PackId,
    /// `>= 2.0` as written, its numbers being `[2, 0]`.
    pub written: String,
    pub minimum: Vec<u32>,
    pub position: Position,
}

impl Requirement {
    /// Whether `version` (`x.y.z`) meets this requirement: the same major
    /// version, since a new major one breaks the packs that use it
    /// (docs/03-rules.md §7.2), and no older than the minimum.
    pub fn accepts(&self, version: &str) -> bool {
        let numbers: Vec<u32> = version
            .split('.')
            .map(|part| part.parse::<u32>().unwrap_or(0))
            .collect();
        let at = |list: &[u32], index: usize| -> u32 { list.get(index).copied().unwrap_or(0) };
        if at(&numbers, 0) != at(&self.minimum, 0) {
            return false;
        }
        (at(&numbers, 1), at(&numbers, 2)) >= (at(&self.minimum, 1), at(&self.minimum, 2))
    }
}

/// Reads the manifest, or `None` if a required field cannot be read.
pub fn read_manifest(node: &Node, diagnostics: &mut Diagnostics) -> Option<Manifest> {
    let mut map: MapReader<'_> = MapReader::of(node, "pack.yaml", diagnostics)?;
    let id: Option<Identifier> = map
        .required("id", diagnostics)
        .and_then(|value| read::identifier(value, diagnostics));
    let name: Option<String> = map
        .required("name", diagnostics)
        .and_then(|value| read::text(value, diagnostics));
    let version: Option<String> = map
        .required("version", diagnostics)
        .and_then(|value| version_text(value, 3, diagnostics));
    let tracker: Option<String> = map
        .required("tracker", diagnostics)
        .and_then(|value| version_text(value, 2, diagnostics));
    let authors: Vec<String> = match map.optional("authors") {
        Some(value) => read::texts(value, diagnostics),
        None => Vec::new(),
    };
    let description: Option<String> = map
        .optional("description")
        .and_then(|value| read::text(value, diagnostics));
    let games: Vec<Identifier> = match map.optional("games") {
        Some(value) => read::identifiers(value, diagnostics),
        None => Vec::new(),
    };
    let layouts: Vec<Identifier> = match map.optional("layouts") {
        Some(value) => read::identifiers(value, diagnostics),
        None => Vec::new(),
    };
    let presets: Vec<Identifier> = match map.optional("presets") {
        Some(value) => read::identifiers(value, diagnostics),
        None => Vec::new(),
    };
    let requires: Vec<Requirement> = match map.optional("requires") {
        Some(value) => read_requirements(value, diagnostics),
        None => Vec::new(),
    };
    let illustration: Option<Node> = map.optional("illustration").cloned();
    map.finish(diagnostics);
    Some(Manifest {
        id: PackId::new(id?),
        name: name?,
        version: version?,
        tracker: tracker?,
        authors,
        description,
        games,
        layouts,
        presets,
        requires,
        illustration,
    })
}

/// `requires: { oot: ">= 0.1" }`: each pack and the lowest version it needs.
fn read_requirements(node: &Node, diagnostics: &mut Diagnostics) -> Vec<Requirement> {
    let Value::Map(entries) = &node.value else {
        diagnostics.error(
            &node.position,
            "`requires` is a map of packs and versions, like `oot: \">= 0.1\"`".to_string(),
        );
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|(key, value)| {
            let pack: Identifier = read::identifier_from(&key.text, &key.position, diagnostics)?;
            let written: String = read::text(value, diagnostics)?;
            let minimum: Option<Vec<u32>> = written
                .trim()
                .trim_start_matches(">=")
                .trim()
                .split('.')
                .map(|part| part.parse::<u32>().ok())
                .collect::<Option<Vec<u32>>>()
                .filter(|numbers| (1..=3).contains(&numbers.len()));
            let Some(minimum) = minimum else {
                diagnostics.error(
                    &value.position,
                    format!("`{written}` is not a version requirement: write it like \">= 0.1\""),
                );
                return None;
            };
            Some(Requirement {
                pack: PackId::new(pack),
                written,
                minimum,
                position: key.position.clone(),
            })
        })
        .collect()
}

/// A version made of `parts` whole numbers separated by dots, written as a text.
fn version_text(node: &Node, parts: usize, diagnostics: &mut Diagnostics) -> Option<String> {
    let written: String = read::text(node, diagnostics)?;
    let is_valid: bool = written.split('.').count() == parts
        && written.split('.').all(|part| {
            !part.is_empty() && part.chars().all(|character| character.is_ascii_digit())
        });
    if !is_valid {
        let example: &str = if parts == 3 { "1.0.0" } else { "0.1" };
        report_invalid_version(&node.position, &written, example, diagnostics);
        return None;
    }
    Some(written)
}

fn report_invalid_version(
    position: &Position,
    written: &str,
    example: &str,
    diagnostics: &mut Diagnostics,
) {
    diagnostics.error(
        position,
        format!("`{written}` is not a valid version: write it like \"{example}\", in quotes"),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::yaml::parse;

    fn read(text: &str) -> (Option<Manifest>, Diagnostics) {
        let node = parse("pack.yaml", text).unwrap();
        let mut diagnostics = Diagnostics::new();
        let manifest = read_manifest(&node, &mut diagnostics);
        (manifest, diagnostics)
    }

    #[test]
    fn a_complete_manifest_is_read() {
        let (manifest, diagnostics) = read(
            "id: oot-standard\nname: OoT Standard\nversion: 1.0.0\ntracker: \"0.1\"\nauthors: [RawZ06]\ngames: [oot]\nlayouts: [compact]\n",
        );

        let manifest = manifest.unwrap();
        assert!(diagnostics.as_slice().is_empty());
        assert_eq!(manifest.id.as_str(), "oot-standard");
        assert_eq!(manifest.version, "1.0.0");
        assert_eq!(manifest.tracker, "0.1");
        assert_eq!(manifest.layouts[0].as_str(), "compact");
    }

    #[test]
    fn missing_keys_and_unknown_keys_are_reported() {
        let (manifest, diagnostics) =
            read("id: oot\nname: OoT\nversion: 1.0.0\nlayout: [compact]\n");

        let messages: Vec<&str> = diagnostics
            .as_slice()
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();
        assert_eq!(manifest, None);
        assert_eq!(
            messages,
            vec![
                "the key `tracker` is missing",
                "unknown key `layout`: did you mean `layouts`?"
            ]
        );
    }

    #[test]
    fn a_tracker_version_written_as_a_number_asks_for_quotes() {
        let (_, diagnostics) = read("id: oot\nname: OoT\nversion: 1.0.0\ntracker: 0.1\n");

        assert_eq!(
            diagnostics.as_slice()[0].message,
            "expected a text: write this decimal number in quotes"
        );
    }

    #[test]
    fn required_packs_are_read_with_their_lowest_version() {
        let (manifest, diagnostics) = read(
            "id: oot-compact\nname: OoT Compact\nversion: 0.1.0\ntracker: \"0.1\"\nrequires:\n  oot: \">= 0.2\"\n",
        );

        assert!(!diagnostics.has_errors());
        let requirement = &manifest.unwrap().requires[0];
        assert_eq!(requirement.pack.as_str(), "oot");
        assert_eq!(requirement.minimum, vec![0, 2]);
    }

    #[test]
    fn a_requirement_needs_the_same_major_version_and_no_older() {
        let (manifest, _) =
            read("id: a\nname: A\nversion: 1.0.0\ntracker: \"0.1\"\nrequires: { oot: \"2.1\" }\n");
        let requirement = &manifest.unwrap().requires[0];

        assert!(requirement.accepts("2.1.0"));
        assert!(requirement.accepts("2.4.3"));
        assert!(!requirement.accepts("2.0.9"));
        assert!(!requirement.accepts("3.0.0"));
    }
}
