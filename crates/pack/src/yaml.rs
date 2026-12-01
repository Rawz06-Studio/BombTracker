//! YAML files as trees of values that remember their position.
//!
//! saphyr reads YAML 1.2, where `no` and `yes` stay texts. This module turns
//! its output into a small tree of our own, and refuses what the pack format
//! forbids: aliases and tags (docs/02-besoins.md §1).

use crate::diagnostic::{Diagnostic, Position};
use saphyr::{LoadableYamlNode, MarkedYamlOwned, Marker, ScalarOwned, YamlDataOwned};
use saphyr_parser::{Event, Parser};

/// A YAML value and where it starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub value: Value,
    pub position: Position,
}

/// The values the pack format uses.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Boolean(bool),
    Integer(i64),
    Float(f64),
    Text(String),
    List(Vec<Node>),
    /// Keys in file order. Keys are always texts in the pack format.
    Map(Vec<(Key, Node)>),
}

/// A key of a map and where it is written.
#[derive(Debug, Clone, PartialEq)]
pub struct Key {
    pub text: String,
    pub position: Position,
}

impl Value {
    /// How the value is called in error messages.
    pub fn kind(&self) -> &'static str {
        match self {
            Value::Null => "nothing",
            Value::Boolean(_) => "true or false",
            Value::Integer(_) => "a number",
            Value::Float(_) => "a decimal number",
            Value::Text(_) => "a text",
            Value::List(_) => "a list",
            Value::Map(_) => "a map",
        }
    }
}

/// Reads the single YAML document of `file`.
pub fn parse(file: &str, text: &str) -> Result<Node, Vec<Diagnostic>> {
    let forbidden: Vec<Diagnostic> = forbidden_features(file, text);
    if !forbidden.is_empty() {
        return Err(forbidden);
    }
    let documents: Vec<MarkedYamlOwned> =
        MarkedYamlOwned::load_from_str(text).map_err(|error| {
            let position: Position = position_of(file, error.marker());
            vec![Diagnostic::error(
                position,
                format!("this is not valid YAML: {}", error.info()),
            )]
        })?;
    let mut documents = documents.into_iter();
    let first: MarkedYamlOwned = match documents.next() {
        Some(document) => document,
        None => {
            return Err(vec![Diagnostic::file_error(
                file.to_string(),
                "the file is empty".to_string(),
            )]);
        }
    };
    if documents.next().is_some() {
        return Err(vec![Diagnostic::file_error(
            file.to_string(),
            "a pack file holds a single YAML document; remove the `---` separators".to_string(),
        )]);
    }
    let mut errors: Vec<Diagnostic> = Vec::new();
    let node: Node = convert(file, first, &mut errors);
    if errors.is_empty() {
        Ok(node)
    } else {
        Err(errors)
    }
}

/// Anchors, aliases and tags, which saphyr would otherwise resolve silently.
fn forbidden_features(file: &str, text: &str) -> Vec<Diagnostic> {
    let mut errors: Vec<Diagnostic> = Vec::new();
    for event in Parser::new_from_str(text) {
        // Syntax errors are reported by the loader, with a better message.
        let Ok((event, span)) = event else {
            break;
        };
        let position: Position = position_of(file, &span.start);
        let (anchor, has_tag): (usize, bool) = match &event {
            Event::Alias(_) => {
                errors.push(Diagnostic::error(
                    position,
                    "aliases (`*name`) are not allowed in packs: write the value again, or use a fragment"
                        .to_string(),
                ));
                continue;
            }
            Event::Scalar(_, _, anchor, tag) => (*anchor, tag.is_some()),
            Event::SequenceStart(anchor, tag) | Event::MappingStart(anchor, tag) => {
                (*anchor, tag.is_some())
            }
            Event::Nothing
            | Event::StreamStart
            | Event::StreamEnd
            | Event::DocumentStart(_)
            | Event::DocumentEnd
            | Event::SequenceEnd
            | Event::MappingEnd => (0, false),
        };
        if anchor != 0 {
            errors.push(Diagnostic::error(
                position.clone(),
                "anchors (`&name`) are not allowed in packs".to_string(),
            ));
        }
        if has_tag {
            errors.push(Diagnostic::error(
                position,
                "tags (`!name`) are not allowed in packs".to_string(),
            ));
        }
    }
    errors
}

fn convert(file: &str, yaml: MarkedYamlOwned, errors: &mut Vec<Diagnostic>) -> Node {
    let position: Position = position_of(file, &yaml.span.start);
    let value: Value = match yaml.data {
        YamlDataOwned::Value(scalar) => convert_scalar(scalar),
        // Plain scalars that saphyr did not resolve keep their text.
        YamlDataOwned::Representation(text, _, _) => Value::Text(text),
        YamlDataOwned::Sequence(items) => Value::List(
            items
                .into_iter()
                .map(|item| convert(file, item, errors))
                .collect(),
        ),
        YamlDataOwned::Mapping(entries) => {
            let mut pairs: Vec<(Key, Node)> = Vec::new();
            for (key, value) in entries {
                let key_position: Position = position_of(file, &key.span.start);
                let key_node: Node = convert(file, key, errors);
                let text: String = match key_node.value {
                    Value::Text(text) => text,
                    Value::Integer(number) => number.to_string(),
                    Value::Null
                    | Value::Boolean(_)
                    | Value::Float(_)
                    | Value::List(_)
                    | Value::Map(_) => {
                        errors.push(Diagnostic::error(
                            key_position.clone(),
                            format!("a key must be a text, not {}", key_node.value.kind()),
                        ));
                        continue;
                    }
                };
                let value_node: Node = convert(file, value, errors);
                pairs.push((
                    Key {
                        text,
                        position: key_position,
                    },
                    value_node,
                ));
            }
            Value::Map(pairs)
        }
        YamlDataOwned::Alias(_) => {
            errors.push(Diagnostic::error(
                position.clone(),
                "aliases (`*name`) are not allowed in packs: write the value again, or use a fragment"
                    .to_string(),
            ));
            Value::Null
        }
        YamlDataOwned::Tagged(_, _) => {
            errors.push(Diagnostic::error(
                position.clone(),
                "tags (`!name`) are not allowed in packs".to_string(),
            ));
            Value::Null
        }
        YamlDataOwned::BadValue => {
            errors.push(Diagnostic::error(
                position.clone(),
                "this value cannot be read".to_string(),
            ));
            Value::Null
        }
    };
    Node { value, position }
}

fn convert_scalar(scalar: ScalarOwned) -> Value {
    match scalar {
        ScalarOwned::Null => Value::Null,
        ScalarOwned::Boolean(boolean) => Value::Boolean(boolean),
        ScalarOwned::Integer(number) => Value::Integer(number),
        ScalarOwned::FloatingPoint(number) => Value::Float(number.into_inner()),
        ScalarOwned::String(text) => Value::Text(text),
    }
}

fn position_of(file: &str, marker: &Marker) -> Position {
    Position {
        file: file.to_string(),
        line: u32::try_from(marker.line()).unwrap_or(u32::MAX),
        column: u32::try_from(marker.col().saturating_add(1)).unwrap_or(u32::MAX),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostic::Location;

    fn map_entries(node: &Node) -> &[(Key, Node)] {
        let Value::Map(entries) = &node.value else {
            panic!("expected a map, found {:?}", node.value);
        };
        entries
    }

    #[test]
    fn values_remember_their_line_and_column() {
        let node = parse("items.yaml", "name: Game\nitems:\n  bow: Fairy Bow\n").unwrap();

        let entries = map_entries(&node);
        let items = &entries[1].1;
        let (bow_key, bow_value) = &map_entries(items)[0];

        assert_eq!(bow_key.text, "bow");
        assert_eq!(bow_key.position.line, 3);
        assert_eq!(bow_key.position.column, 3);
        assert_eq!(bow_value.value, Value::Text("Fairy Bow".to_string()));
        assert_eq!(bow_value.position.column, 8);
    }

    #[test]
    fn yes_and_no_stay_texts() {
        let node = parse("a.yaml", "a: no\nb: yes\nc: true\n").unwrap();

        let entries = map_entries(&node);

        assert_eq!(entries[0].1.value, Value::Text("no".to_string()));
        assert_eq!(entries[1].1.value, Value::Text("yes".to_string()));
        assert_eq!(entries[2].1.value, Value::Boolean(true));
    }

    #[test]
    fn aliases_are_refused() {
        let errors = parse("a.yaml", "a: &bow Fairy Bow\nb: *bow\n").unwrap_err();

        assert_eq!(errors.len(), 2);
        assert!(errors[0].message.contains("anchors"));
        assert!(errors[1].message.contains("aliases"));
        assert_eq!(
            errors[1].location,
            Location::At(Position {
                file: "a.yaml".to_string(),
                line: 2,
                column: 4
            })
        );
    }

    #[test]
    fn tags_are_refused() {
        let errors = parse("a.yaml", "a: !!str 12\n").unwrap_err();

        assert!(errors[0].message.contains("tags"));
    }

    #[test]
    fn invalid_yaml_points_to_the_problem() {
        let errors = parse("a.yaml", "a: [1, 2\n").unwrap_err();

        assert!(errors[0].message.starts_with("this is not valid YAML"));
    }

    #[test]
    fn an_empty_file_is_refused() {
        let errors = parse("a.yaml", "").unwrap_err();

        assert_eq!(errors[0].message, "the file is empty");
    }
}
