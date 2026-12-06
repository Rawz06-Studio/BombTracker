//! The composition screen (docs/07-interface.md §3.2): the player starts from
//! a preset or from nothing, then ticks the layouts to show.

use tracker_domain::composition::Composition;
use tracker_domain::id::LayoutId;

/// The composition showing exactly the `chosen` layouts. The layouts of
/// `start` keep their places; the others are added side by side, in the
/// order they are chosen.
pub fn compose(start: Option<&Composition>, chosen: &[LayoutId]) -> Composition {
    let mut composition: Composition = match start {
        Some(preset) => preset.clone(),
        None => Composition::empty(),
    };
    let unchosen: Vec<LayoutId> = composition
        .layouts()
        .into_iter()
        .filter(|layout| !chosen.contains(layout))
        .cloned()
        .collect();
    for layout in &unchosen {
        composition.remove(layout);
    }
    for layout in chosen {
        // `add` also shows a layout that the preset hides.
        composition.add(layout.clone());
    }
    composition
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracker_domain::id::{Identifier, PackId};

    fn layout(name: &str) -> LayoutId {
        LayoutId::new(
            PackId::new(Identifier::parse("oot-test").unwrap()),
            Identifier::parse(name).unwrap(),
        )
    }

    fn preset() -> Composition {
        let mut composition: Composition = Composition::empty();
        composition.add(layout("compact"));
        composition.add(layout("notes"));
        composition.add(layout("keys"));
        composition.hide(&layout("keys"));
        composition
    }

    #[test]
    fn without_a_preset_the_layouts_are_side_by_side() {
        let composition: Composition = compose(None, &[layout("compact"), layout("notes")]);
        assert_eq!(
            composition.layouts(),
            vec![&layout("compact"), &layout("notes")]
        );
    }

    #[test]
    fn the_preset_is_kept_when_nothing_changes() {
        let chosen: [LayoutId; 2] = [layout("notes"), layout("compact")];
        let mut expected: Composition = preset();
        expected.remove(&layout("keys"));
        assert_eq!(compose(Some(&preset()), &chosen), expected);
    }

    #[test]
    fn unticked_layouts_leave_and_ticked_ones_join() {
        let chosen: [LayoutId; 3] = [layout("compact"), layout("keys"), layout("hints")];
        let composition: Composition = compose(Some(&preset()), &chosen);
        assert_eq!(
            composition.layouts(),
            vec![&layout("compact"), &layout("keys"), &layout("hints")]
        );
        assert!(!composition.is_hidden(&layout("keys")));
    }
}
