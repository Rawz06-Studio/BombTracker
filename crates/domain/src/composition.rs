//! Compositions: several layouts on screen and how they share the window
//! (docs/04-modele-domaine.md §7, docs/05-format-packs.md §8).

use crate::id::LayoutId;
use std::collections::BTreeSet;

/// How the parts of a split follow each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Side by side.
    Row,
    /// One under the other.
    Column,
}

/// A side of a pane, where another layout can be dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

/// The window, cut into zones: a single layout, or a split of zones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Arrangement {
    Pane(LayoutId),
    Split(Split),
}

/// Zones side by side or one under the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Split {
    pub direction: Direction,
    pub parts: Vec<Part>,
}

/// A zone of a split and its share of the space. Shares are weights: two
/// parts of 70 and 30 take 70 % and 30 %.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub share: u32,
    pub arrangement: Arrangement,
}

/// The share given to a new part when nothing else says.
const DEFAULT_SHARE: u32 = 100;

/// The layouts on screen, their arrangement and the ones hidden for now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Composition {
    arrangement: Option<Arrangement>,
    hidden: BTreeSet<LayoutId>,
}

impl Composition {
    /// A composition with nothing on screen.
    pub fn empty() -> Composition {
        Composition {
            arrangement: None,
            hidden: BTreeSet::new(),
        }
    }

    /// A composition with this arrangement, every layout shown.
    pub fn arranged(arrangement: Arrangement) -> Composition {
        Composition {
            arrangement: Some(arrangement),
            hidden: BTreeSet::new(),
        }
    }

    pub fn arrangement(&self) -> Option<&Arrangement> {
        self.arrangement.as_ref()
    }

    /// Every layout of the composition, hidden ones included, left to right
    /// and top to bottom.
    pub fn layouts(&self) -> Vec<&LayoutId> {
        let mut layouts: Vec<&LayoutId> = Vec::new();
        if let Some(arrangement) = &self.arrangement {
            collect_layouts(arrangement, &mut layouts);
        }
        layouts
    }

    pub fn contains(&self, layout: &LayoutId) -> bool {
        self.layouts().contains(&layout)
    }

    pub fn is_hidden(&self, layout: &LayoutId) -> bool {
        self.hidden.contains(layout)
    }

    /// The arrangement without the hidden layouts: their space goes to the
    /// other zones of their split.
    pub fn visible_arrangement(&self) -> Option<Arrangement> {
        let arrangement: &Arrangement = self.arrangement.as_ref()?;
        without(arrangement, &|layout| self.hidden.contains(layout))
    }

    /// Adds `layout` at the right of the whole window.
    pub fn add(&mut self, layout: LayoutId) {
        if self.contains(&layout) {
            self.hidden.remove(&layout);
            return;
        }
        let pane: Arrangement = Arrangement::Pane(layout);
        self.arrangement = Some(match self.arrangement.take() {
            None => pane,
            Some(Arrangement::Split(mut split)) if split.direction == Direction::Row => {
                split.parts.push(Part {
                    share: DEFAULT_SHARE,
                    arrangement: pane,
                });
                Arrangement::Split(split)
            }
            Some(existing) => Arrangement::Split(Split {
                direction: Direction::Row,
                parts: vec![
                    Part {
                        share: DEFAULT_SHARE,
                        arrangement: existing,
                    },
                    Part {
                        share: DEFAULT_SHARE,
                        arrangement: pane,
                    },
                ],
            }),
        });
    }

    /// Takes `layout` out of the composition.
    pub fn remove(&mut self, layout: &LayoutId) {
        self.hidden.remove(layout);
        self.arrangement = self
            .arrangement
            .take()
            .and_then(|arrangement| without(&arrangement, &|candidate| candidate == layout));
    }

    pub fn hide(&mut self, layout: &LayoutId) {
        if self.contains(layout) {
            self.hidden.insert(layout.clone());
        }
    }

    pub fn show(&mut self, layout: &LayoutId) {
        self.hidden.remove(layout);
    }

    /// Moves `layout` next to `target`, on its `edge`: the target's zone is
    /// cut in two (docs/07-interface.md §3.4).
    pub fn move_next_to(&mut self, layout: &LayoutId, target: &LayoutId, edge: Edge) {
        if layout == target || !self.contains(layout) || !self.contains(target) {
            return;
        }
        let was_hidden: bool = self.hidden.contains(layout);
        self.remove(layout);
        if let Some(arrangement) = self.arrangement.take() {
            self.arrangement = Some(insert_next_to(arrangement, layout, target, edge));
        }
        if was_hidden {
            self.hidden.insert(layout.clone());
        }
    }

    /// Gives new shares to the parts of the split found at `path` (indices of
    /// parts from the root). Ignored if the path or the count is wrong.
    pub fn resize(&mut self, path: &[usize], shares: &[u32]) {
        let Some(arrangement) = self.arrangement.as_mut() else {
            return;
        };
        let Some(Arrangement::Split(split)) = arrangement_at(arrangement, path) else {
            return;
        };
        if split.parts.len() != shares.len() || shares.iter().all(|share| *share == 0) {
            return;
        }
        for (part, share) in split.parts.iter_mut().zip(shares) {
            part.share = *share;
        }
    }
}

fn collect_layouts<'a>(arrangement: &'a Arrangement, layouts: &mut Vec<&'a LayoutId>) {
    match arrangement {
        Arrangement::Pane(layout) => layouts.push(layout),
        Arrangement::Split(split) => {
            for part in &split.parts {
                collect_layouts(&part.arrangement, layouts);
            }
        }
    }
}

/// `arrangement` without the panes `removed` says yes to; a split left with a
/// single part becomes that part.
fn without(arrangement: &Arrangement, removed: &dyn Fn(&LayoutId) -> bool) -> Option<Arrangement> {
    match arrangement {
        Arrangement::Pane(layout) => {
            if removed(layout) {
                None
            } else {
                Some(arrangement.clone())
            }
        }
        Arrangement::Split(split) => {
            let mut parts: Vec<Part> = split
                .parts
                .iter()
                .filter_map(|part| {
                    without(&part.arrangement, removed).map(|kept| Part {
                        share: part.share,
                        arrangement: kept,
                    })
                })
                .collect();
            match parts.len() {
                0 => None,
                1 => parts.pop().map(|part| part.arrangement),
                _ => Some(Arrangement::Split(Split {
                    direction: split.direction,
                    parts,
                })),
            }
        }
    }
}

fn insert_next_to(
    arrangement: Arrangement,
    layout: &LayoutId,
    target: &LayoutId,
    edge: Edge,
) -> Arrangement {
    match arrangement {
        Arrangement::Pane(pane) if &pane == target => {
            let direction: Direction = match edge {
                Edge::Left | Edge::Right => Direction::Row,
                Edge::Top | Edge::Bottom => Direction::Column,
            };
            let moved: Part = Part {
                share: DEFAULT_SHARE,
                arrangement: Arrangement::Pane(layout.clone()),
            };
            let existing: Part = Part {
                share: DEFAULT_SHARE,
                arrangement: Arrangement::Pane(pane),
            };
            let parts: Vec<Part> = match edge {
                Edge::Left | Edge::Top => vec![moved, existing],
                Edge::Right | Edge::Bottom => vec![existing, moved],
            };
            Arrangement::Split(Split { direction, parts })
        }
        Arrangement::Pane(pane) => Arrangement::Pane(pane),
        Arrangement::Split(split) => Arrangement::Split(Split {
            direction: split.direction,
            parts: split
                .parts
                .into_iter()
                .map(|part| Part {
                    share: part.share,
                    arrangement: insert_next_to(part.arrangement, layout, target, edge),
                })
                .collect(),
        }),
    }
}

fn arrangement_at<'a>(
    arrangement: &'a mut Arrangement,
    path: &[usize],
) -> Option<&'a mut Arrangement> {
    let Some((first, rest)) = path.split_first() else {
        return Some(arrangement);
    };
    let Arrangement::Split(split) = arrangement else {
        return None;
    };
    let part: &mut Part = split.parts.get_mut(*first)?;
    arrangement_at(&mut part.arrangement, rest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::{Identifier, PackId};

    fn layout(name: &str) -> LayoutId {
        LayoutId::new(
            PackId::new(Identifier::parse("oot-standard").unwrap()),
            Identifier::parse(name).unwrap(),
        )
    }

    fn names(composition: &Composition) -> Vec<String> {
        composition
            .layouts()
            .iter()
            .map(|id| id.name().to_string())
            .collect()
    }

    #[test]
    fn added_layouts_go_side_by_side() {
        let mut composition = Composition::empty();

        composition.add(layout("compact"));
        composition.add(layout("keys"));

        assert_eq!(names(&composition), vec!["compact", "keys"]);
        let Some(Arrangement::Split(split)) = composition.arrangement() else {
            panic!("two layouts make a split");
        };
        assert_eq!(split.direction, Direction::Row);
    }

    #[test]
    fn a_hidden_layout_leaves_its_space_to_the_others() {
        let mut composition = Composition::empty();
        composition.add(layout("compact"));
        composition.add(layout("keys"));

        composition.hide(&layout("keys"));

        assert_eq!(
            composition.visible_arrangement(),
            Some(Arrangement::Pane(layout("compact")))
        );
        assert!(composition.contains(&layout("keys")));
    }

    #[test]
    fn dropping_a_layout_under_another_cuts_its_zone() {
        let mut composition = Composition::empty();
        composition.add(layout("compact"));
        composition.add(layout("keys"));
        composition.add(layout("hints"));

        composition.move_next_to(&layout("hints"), &layout("keys"), Edge::Bottom);

        let Some(Arrangement::Split(row)) = composition.arrangement() else {
            panic!("expected a row");
        };
        assert_eq!(row.parts.len(), 2);
        let Arrangement::Split(column) = &row.parts[1].arrangement else {
            panic!("keys and hints share a column");
        };
        assert_eq!(column.direction, Direction::Column);
        assert_eq!(names(&composition), vec!["compact", "keys", "hints"]);
    }

    #[test]
    fn removing_a_layout_collapses_its_split() {
        let mut composition = Composition::empty();
        composition.add(layout("compact"));
        composition.add(layout("keys"));

        composition.remove(&layout("compact"));

        assert_eq!(
            composition.arrangement(),
            Some(&Arrangement::Pane(layout("keys")))
        );
    }

    #[test]
    fn a_split_can_be_resized() {
        let mut composition = Composition::empty();
        composition.add(layout("compact"));
        composition.add(layout("keys"));

        composition.resize(&[], &[70, 30]);

        let Some(Arrangement::Split(split)) = composition.arrangement() else {
            panic!("expected a split");
        };
        assert_eq!(split.parts[0].share, 70);
        assert_eq!(split.parts[1].share, 30);
    }
}

/// A ready-made composition offered by a pack (docs/05-format-packs.md §8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    /// `pack/name`, like a layout id.
    pub id: LayoutId,
    pub name: String,
    pub composition: Composition,
}
