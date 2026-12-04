//! The recent sessions of the home screen (docs/07-interface.md §3.1).
//!
//! A session is a composition and its state. The host keeps each saved
//! session under its id; this module decides which ones the home screen
//! lists, in which order, and which ones can be forgotten.

use crate::library::Library;
use crate::settings::WindowPlace;
use std::collections::BTreeSet;
use tracker_domain::composition::{Composition, Preset};
use tracker_domain::id::LayoutId;

/// How many sessions the home screen keeps; older ones are forgotten.
pub const MAX_RECENT_SESSIONS: usize = 10;

/// One line of the recent sessions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentSession {
    /// The key under which the host keeps the saved session.
    pub id: String,
    /// What the player sees, such as the name of the preset.
    pub title: String,
    /// The room the session was shared in, if any.
    pub room: Option<String>,
    /// When it was last saved, in milliseconds since 1970.
    pub saved_at: u64,
    /// Where the desktop window was, to put it back when the session opens.
    pub window: Option<WindowPlace>,
}

/// The recent sessions after one was saved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remembered {
    /// Newest first, at most [`MAX_RECENT_SESSIONS`].
    pub sessions: Vec<RecentSession>,
    /// The ids that no longer fit: the host can delete their saves.
    pub forgotten: Vec<String>,
}

/// Puts `saved` first in `sessions`, replacing its older line, and drops what
/// no longer fits.
pub fn remember(sessions: Vec<RecentSession>, saved: RecentSession) -> Remembered {
    let mut kept: Vec<RecentSession> = vec![saved.clone()];
    kept.extend(
        sessions
            .into_iter()
            .filter(|session| session.id != saved.id),
    );
    let forgotten: Vec<String> = kept
        .split_off(MAX_RECENT_SESSIONS.min(kept.len()))
        .into_iter()
        .map(|session| session.id)
        .collect();
    Remembered {
        sessions: kept,
        forgotten,
    }
}

/// Removes the session `id` from the list, when the player forgets it.
pub fn forget(sessions: Vec<RecentSession>, id: &str) -> Vec<RecentSession> {
    sessions
        .into_iter()
        .filter(|session| session.id != id)
        .collect()
}

/// The title of a session: the name of the preset it shows, else the names of
/// its layouts.
pub fn session_title(library: &Library, composition: &Composition) -> String {
    let layouts: Vec<&LayoutId> = composition.layouts();
    let shown: BTreeSet<&LayoutId> = layouts.iter().copied().collect();
    let same_layouts = |preset: &&Preset| {
        let offered: BTreeSet<&LayoutId> = preset.composition.layouts().into_iter().collect();
        offered == shown
    };
    if let Some(preset) = library.presets().iter().find(same_layouts) {
        return preset.name.clone();
    }
    let names: Vec<String> = layouts
        .iter()
        .map(|id| match library.layout(id) {
            Some(themed) => themed.layout.name.clone(),
            None => id.to_string(),
        })
        .collect();
    if names.is_empty() {
        "Empty tracker".to_string()
    } else {
        names.join(" + ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::ThemedLayout;
    use tracker_domain::id::{Identifier, PackId};
    use tracker_domain::layout::{Layout, LayoutBody, Resize};
    use tracker_domain::theme::Theme;

    fn layout_id(name: &str) -> LayoutId {
        LayoutId::new(
            PackId::new(Identifier::parse("oot-test").unwrap()),
            Identifier::parse(name).unwrap(),
        )
    }

    fn layout(name: &str, shown_name: &str) -> ThemedLayout {
        ThemedLayout {
            layout: Layout {
                id: layout_id(name),
                name: shown_name.to_string(),
                theme: None,
                resize: Resize::Scale,
                body: LayoutBody::Flow {
                    background: None,
                    content: Vec::new(),
                },
            },
            theme: Theme::standard(),
        }
    }

    fn composition(names: &[&str]) -> Composition {
        let mut composition: Composition = Composition::empty();
        for name in names {
            composition.add(layout_id(name));
        }
        composition
    }

    fn library() -> Library {
        let preset: Preset = Preset {
            id: layout_id("standard"),
            name: "Standard".to_string(),
            composition: composition(&["oot64", "notes"]),
        };
        Library::new(
            Vec::new(),
            vec![layout("oot64", "OoT 64"), layout("notes", "Notes")],
            vec![preset],
        )
    }

    #[test]
    fn a_session_showing_a_preset_takes_its_name() {
        let title: String = session_title(&library(), &composition(&["notes", "oot64"]));
        assert_eq!(title, "Standard");
    }

    #[test]
    fn another_session_is_named_after_its_layouts() {
        assert_eq!(
            session_title(&library(), &composition(&["oot64"])),
            "OoT 64"
        );
        assert_eq!(
            session_title(&library(), &composition(&[])),
            "Empty tracker"
        );
    }

    fn session(id: &str, saved_at: u64) -> RecentSession {
        RecentSession {
            id: id.to_string(),
            title: format!("Session {id}"),
            room: None,
            saved_at,
            window: None,
        }
    }

    fn ids(sessions: &[RecentSession]) -> Vec<&str> {
        sessions.iter().map(|session| session.id.as_str()).collect()
    }

    #[test]
    fn the_session_saved_last_comes_first() {
        let remembered: Remembered =
            remember(vec![session("a", 1), session("b", 2)], session("c", 3));
        assert_eq!(ids(&remembered.sessions), vec!["c", "a", "b"]);
        assert!(remembered.forgotten.is_empty());
    }

    #[test]
    fn saving_again_moves_the_session_without_a_copy() {
        let remembered: Remembered =
            remember(vec![session("a", 1), session("b", 2)], session("b", 5));
        assert_eq!(ids(&remembered.sessions), vec!["b", "a"]);
        assert_eq!(remembered.sessions[0].saved_at, 5);
    }

    #[test]
    fn the_oldest_sessions_are_forgotten() {
        let full: Vec<RecentSession> = (0..MAX_RECENT_SESSIONS)
            .map(|index| session(&index.to_string(), 0))
            .collect();
        let remembered: Remembered = remember(full, session("new", 1));
        assert_eq!(remembered.sessions.len(), MAX_RECENT_SESSIONS);
        assert_eq!(remembered.sessions[0].id, "new");
        let last: String = (MAX_RECENT_SESSIONS - 1).to_string();
        assert_eq!(remembered.forgotten, vec![last]);
    }

    #[test]
    fn a_forgotten_session_leaves_the_list() {
        let left: Vec<RecentSession> = forget(vec![session("a", 1), session("b", 2)], "a");
        assert_eq!(ids(&left), vec!["b"]);
    }
}
