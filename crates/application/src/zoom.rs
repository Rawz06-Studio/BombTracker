//! The zoom of the tracker (docs/07-interface.md §3.3). Layouts keep the size
//! they are defined with; the player makes the whole tracker bigger on demand.

/// How much bigger the tracker is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zoom {
    /// x1, the size the layouts are defined with.
    Normal,
    /// x1.5.
    OneAndAHalf,
    /// x2.
    Double,
}

impl Zoom {
    /// Every zoom offered, smallest first.
    pub const ALL: [Zoom; 3] = [Zoom::Normal, Zoom::OneAndAHalf, Zoom::Double];

    /// The zoom as a percentage: 100, 150 or 200.
    pub fn percent(self) -> u32 {
        match self {
            Zoom::Normal => 100,
            Zoom::OneAndAHalf => 150,
            Zoom::Double => 200,
        }
    }

    /// The zoom of a percentage; `None` for any other value.
    pub fn from_percent(percent: u32) -> Option<Zoom> {
        Zoom::ALL.into_iter().find(|zoom| zoom.percent() == percent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zoom_is_read_back_from_its_percentage() {
        for zoom in Zoom::ALL {
            assert_eq!(Zoom::from_percent(zoom.percent()), Some(zoom));
        }
    }

    #[test]
    fn only_the_offered_zooms_exist() {
        assert_eq!(Zoom::from_percent(120), None);
    }
}
