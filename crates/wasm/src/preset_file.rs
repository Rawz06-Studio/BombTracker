//! Writes the composition on screen as a preset file (docs/05-format-packs.md §8),
//! so that the player can keep it or put it in a pack.

use tracker_domain::composition::{Arrangement, Composition, Direction};

/// The YAML of a preset called `name` with the arrangement of `composition`.
pub fn preset_yaml(name: &str, composition: &Composition) -> String {
    let mut lines: Vec<String> = vec![
        "# yaml-language-server: $schema=../../../schemas/preset.schema.json".to_string(),
        format!("name: {}", quoted(name)),
    ];
    match composition.visible_arrangement() {
        Some(arrangement) => {
            lines.push("arrangement:".to_string());
            write_arrangement(&arrangement, 1, &mut lines);
        }
        None => lines.push("layouts: []".to_string()),
    }
    lines.join("\n") + "\n"
}

fn write_arrangement(arrangement: &Arrangement, depth: usize, lines: &mut Vec<String>) {
    let indent: String = "  ".repeat(depth);
    match arrangement {
        Arrangement::Pane(layout) => lines.push(format!("{indent}{layout}")),
        Arrangement::Split(split) => {
            let key: &str = match split.direction {
                Direction::Row => "row",
                Direction::Column => "column",
            };
            lines.push(format!("{indent}{key}:"));
            for part in &split.parts {
                write_part(part, depth + 1, lines);
            }
        }
    }
}

/// A part of a split, as a list entry. Layouts keep their size, so a part
/// has no share (docs/05-format-packs.md §8).
fn write_part(part: &Arrangement, depth: usize, lines: &mut Vec<String>) {
    let indent: String = "  ".repeat(depth);
    match part {
        Arrangement::Pane(layout) => lines.push(format!("{indent}- {layout}")),
        Arrangement::Split(_) => {
            let mut nested: Vec<String> = Vec::new();
            write_arrangement(part, depth + 1, &mut nested);
            if let Some(first) = nested.first_mut() {
                *first = format!("{indent}- {}", first.trim_start());
            }
            lines.extend(nested);
        }
    }
}

/// A text that YAML reads back as written.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracker_domain::id::LayoutId;

    #[test]
    fn a_composition_becomes_a_preset_file() {
        let mut composition = Composition::empty();
        composition.add(LayoutId::parse("oot-standard/compact").unwrap());
        composition.add(LayoutId::parse("oot-standard/notes").unwrap());

        let yaml = preset_yaml("My race", &composition);

        assert!(yaml.contains("name: \"My race\"\narrangement:\n  row:\n"));
        assert!(yaml.contains("    - oot-standard/compact\n"));
        assert!(yaml.contains("    - oot-standard/notes\n"));
    }
}
