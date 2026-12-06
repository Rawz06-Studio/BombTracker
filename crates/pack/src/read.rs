//! Small helpers to read YAML values and report what is wrong with them.
//!
//! Every helper records a diagnostic and returns `None` when the value does not
//! fit, so that reading goes on and the author sees every problem at once.

use crate::diagnostic::{Diagnostics, Position};
use crate::suggest::with_suggestion;
use crate::yaml::{Key, Node, Value};
use tracker_domain::id::Identifier;

/// Reads the keys of a map and reports the keys nobody asked for.
pub struct MapReader<'a> {
    entries: &'a [(Key, Node)],
    used: Vec<bool>,
    position: &'a Position,
    /// Every key asked for, to suggest one for a misspelled key.
    known_keys: Vec<String>,
}

impl<'a> MapReader<'a> {
    /// Starts reading `node`, which must be a map. `what` names it in errors.
    pub fn of(node: &'a Node, what: &str, diagnostics: &mut Diagnostics) -> Option<MapReader<'a>> {
        match &node.value {
            Value::Map(entries) => Some(MapReader {
                entries,
                used: vec![false; entries.len()],
                position: &node.position,
                known_keys: Vec::new(),
            }),
            Value::Null
            | Value::Boolean(_)
            | Value::Integer(_)
            | Value::Float(_)
            | Value::Text(_)
            | Value::List(_) => {
                diagnostics.error(
                    &node.position,
                    format!("{what} must be a map of keys, not {}", node.value.kind()),
                );
                None
            }
        }
    }

    /// The value of `key`, if it is written.
    pub fn optional(&mut self, key: &str) -> Option<&'a Node> {
        self.known_keys.push(key.to_string());
        for (index, (entry_key, value)) in self.entries.iter().enumerate() {
            if entry_key.text == key {
                if let Some(used) = self.used.get_mut(index) {
                    *used = true;
                }
                return Some(value);
            }
        }
        None
    }

    /// The value of `key`, which must be written.
    pub fn required(&mut self, key: &str, diagnostics: &mut Diagnostics) -> Option<&'a Node> {
        let value: Option<&'a Node> = self.optional(key);
        if value.is_none() {
            diagnostics.error(self.position, format!("the key `{key}` is missing"));
        }
        value
    }

    /// Reports every key that was never read: it is unknown, or misspelled.
    pub fn finish(self, diagnostics: &mut Diagnostics) {
        for ((key, _), used) in self.entries.iter().zip(self.used) {
            if !used {
                let message: String = with_suggestion(
                    format!("unknown key `{}`", key.text),
                    &key.text,
                    self.known_keys.iter().map(String::as_str),
                );
                diagnostics.error(&key.position, message);
            }
        }
    }
}

/// A text. Whole numbers are accepted and kept as written (`30` for a bomb bag).
pub fn text(node: &Node, diagnostics: &mut Diagnostics) -> Option<String> {
    match &node.value {
        Value::Text(text) => Some(text.clone()),
        Value::Integer(number) => Some(number.to_string()),
        Value::Float(_) => {
            diagnostics.error(
                &node.position,
                "expected a text: write this decimal number in quotes".to_string(),
            );
            None
        }
        Value::Null | Value::Boolean(_) | Value::List(_) | Value::Map(_) => {
            diagnostics.error(
                &node.position,
                format!("expected a text, not {}", node.value.kind()),
            );
            None
        }
    }
}

/// An identifier: lowercase letters, digits and hyphens.
pub fn identifier(node: &Node, diagnostics: &mut Diagnostics) -> Option<Identifier> {
    let written: String = text(node, diagnostics)?;
    identifier_from(&written, &node.position, diagnostics)
}

/// Checks an identifier read elsewhere, such as a map key.
pub fn identifier_from(
    written: &str,
    position: &Position,
    diagnostics: &mut Diagnostics,
) -> Option<Identifier> {
    match Identifier::parse(written) {
        Ok(identifier) => Some(identifier),
        Err(error) => {
            diagnostics.error(
                position,
                format!("`{written}` is not a valid name: {error}"),
            );
            None
        }
    }
}

/// A whole number from 0 up.
pub fn unsigned(node: &Node, diagnostics: &mut Diagnostics) -> Option<u32> {
    match &node.value {
        Value::Integer(number) => match u32::try_from(*number) {
            Ok(value) => Some(value),
            Err(_) => {
                diagnostics.error(
                    &node.position,
                    format!("expected a whole number from 0 to {}", u32::MAX),
                );
                None
            }
        },
        Value::Null
        | Value::Boolean(_)
        | Value::Float(_)
        | Value::Text(_)
        | Value::List(_)
        | Value::Map(_) => {
            diagnostics.error(
                &node.position,
                format!("expected a whole number, not {}", node.value.kind()),
            );
            None
        }
    }
}

/// `true` or `false`.
pub fn boolean(node: &Node, diagnostics: &mut Diagnostics) -> Option<bool> {
    match &node.value {
        Value::Boolean(value) => Some(*value),
        Value::Null
        | Value::Integer(_)
        | Value::Float(_)
        | Value::Text(_)
        | Value::List(_)
        | Value::Map(_) => {
            diagnostics.error(
                &node.position,
                format!("expected true or false, not {}", node.value.kind()),
            );
            None
        }
    }
}

/// A list.
pub fn list<'a>(node: &'a Node, diagnostics: &mut Diagnostics) -> Option<&'a [Node]> {
    match &node.value {
        Value::List(items) => Some(items),
        Value::Null
        | Value::Boolean(_)
        | Value::Integer(_)
        | Value::Float(_)
        | Value::Text(_)
        | Value::Map(_) => {
            diagnostics.error(
                &node.position,
                format!("expected a list, not {}", node.value.kind()),
            );
            None
        }
    }
}

/// A list of identifiers, such as `games: [oot]`.
pub fn identifiers(node: &Node, diagnostics: &mut Diagnostics) -> Vec<Identifier> {
    let Some(items) = list(node, diagnostics) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| identifier(item, diagnostics))
        .collect()
}

/// A list of texts, such as `authors: [RawZ06]`.
pub fn texts(node: &Node, diagnostics: &mut Diagnostics) -> Vec<String> {
    let Some(items) = list(node, diagnostics) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| text(item, diagnostics))
        .collect()
}
