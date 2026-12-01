//! "did you mean…?" for misspelled names (docs/05-format-packs.md §9).

/// The candidate closest to `written`, if it is close enough to be a typo.
pub fn closest<'a>(
    written: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> Option<&'a str> {
    // Allow about one mistake every three letters, and at least one.
    let allowed: usize = (written.chars().count() / 3).max(1);
    candidates
        .into_iter()
        .filter(|candidate| *candidate != written)
        .map(|candidate| (edit_distance(written, candidate), candidate))
        .filter(|(distance, _)| *distance <= allowed)
        .min_by_key(|(distance, _)| *distance)
        .map(|(_, candidate)| candidate)
}

/// `message`, followed by a suggestion when one of `candidates` is close.
pub fn with_suggestion<'a>(
    message: String,
    written: &str,
    candidates: impl IntoIterator<Item = &'a str>,
) -> String {
    match closest(written, candidates) {
        Some(suggestion) => format!("{message}: did you mean `{suggestion}`?"),
        None => message,
    }
}

/// The number of letters to add, remove, change or swap with a neighbour to
/// go from `left` to `right` (optimal string alignment distance).
fn edit_distance(left: &str, right: &str) -> usize {
    let left: Vec<char> = left.chars().collect();
    let right: Vec<char> = right.chars().collect();
    let columns: usize = right.len() + 1;
    // distances[row * columns + column]: from left[..row] to right[..column].
    let mut distances: Vec<usize> = vec![0; (left.len() + 1) * columns];
    for row in 0..=left.len() {
        for column in 0..=right.len() {
            let distance: usize = if row == 0 || column == 0 {
                row.max(column)
            } else {
                let same: bool = left.get(row - 1) == right.get(column - 1);
                let substitution: usize =
                    cell(&distances, columns, row - 1, column - 1) + usize::from(!same);
                let deletion: usize = cell(&distances, columns, row - 1, column) + 1;
                let insertion: usize = cell(&distances, columns, row, column - 1) + 1;
                let mut best: usize = substitution.min(deletion).min(insertion);
                let swapped: bool = row > 1
                    && column > 1
                    && left.get(row - 1) == right.get(column - 2)
                    && left.get(row - 2) == right.get(column - 1);
                if swapped {
                    best = best.min(cell(&distances, columns, row - 2, column - 2) + 1);
                }
                best
            };
            if let Some(slot) = distances.get_mut(row * columns + column) {
                *slot = distance;
            }
        }
    }
    cell(&distances, columns, left.len(), right.len())
}

fn cell(distances: &[usize], columns: usize, row: usize, column: usize) -> usize {
    distances
        .get(row * columns + column)
        .copied()
        .unwrap_or(usize::MAX / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typo_finds_the_intended_name() {
        let suggestion = closest("hookshoot", ["hookshot", "longshot", "bow"]);

        assert_eq!(suggestion, Some("hookshot"));
    }

    #[test]
    fn a_very_different_name_has_no_suggestion() {
        assert_eq!(closest("boomerang", ["hookshot", "bow"]), None);
    }

    #[test]
    fn swapped_letters_are_found() {
        assert_eq!(closest("colums", ["columns", "gap"]), Some("columns"));
    }

    #[test]
    fn the_message_ends_with_the_suggestion() {
        let message = with_suggestion(
            "unknown key `stpes`".to_string(),
            "stpes",
            ["steps", "name"],
        );

        assert_eq!(message, "unknown key `stpes`: did you mean `steps`?");
    }
}
