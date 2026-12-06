//! What the loaded packs offer: their games, their layouts and themes.

use tracker_domain::composition::Preset;
use tracker_domain::game::Game;
use tracker_domain::id::LayoutId;
use tracker_domain::layout::Layout;
use tracker_domain::theme::Theme;

/// A layout and the theme it is drawn with.
#[derive(Debug, Clone, PartialEq)]
pub struct ThemedLayout {
    pub layout: Layout,
    pub theme: Theme,
}

/// The games and layouts of every loaded pack.
#[derive(Debug, Clone, PartialEq)]
pub struct Library {
    games: Vec<Game>,
    layouts: Vec<ThemedLayout>,
    presets: Vec<Preset>,
}

impl Library {
    pub fn new(games: Vec<Game>, layouts: Vec<ThemedLayout>, presets: Vec<Preset>) -> Library {
        Library {
            games,
            layouts,
            presets,
        }
    }

    pub fn presets(&self) -> &[Preset] {
        &self.presets
    }

    pub fn preset(&self, id: &LayoutId) -> Option<&Preset> {
        self.presets.iter().find(|preset| &preset.id == id)
    }

    pub fn games(&self) -> &[Game] {
        &self.games
    }

    /// Every layout, in the order of the packs.
    pub fn layouts(&self) -> &[ThemedLayout] {
        &self.layouts
    }

    pub fn layout(&self, id: &LayoutId) -> Option<&ThemedLayout> {
        self.layouts.iter().find(|themed| &themed.layout.id == id)
    }
}
