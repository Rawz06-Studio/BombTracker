//! Keyboard shortcuts (docs/07-interface.md §4). The engine decides what a key
//! does; the host only carries it out, for example by asking a confirmation.

/// A key pressed with its modifiers. `key` is the key's value, such as "z"
/// or "Escape". `command` is Ctrl, or Cmd on macOS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPress {
    pub key: String,
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
}

/// What a shortcut asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shortcut {
    Undo,
    Redo,
    ToggleArranging,
    /// Reset, after the player confirms.
    Reset,
    /// Show or hide the toolbar; close what is open.
    Escape,
    /// Back to the home screen.
    Home,
    /// Open the "Join room" dialog.
    JoinRoom,
}

/// The shortcut of `press`, if it has one.
pub fn shortcut_for(press: &KeyPress) -> Option<Shortcut> {
    if press.alt {
        return None;
    }
    let key: String = press.key.to_lowercase();
    match (press.command, press.shift, key.as_str()) {
        (true, false, "z") => Some(Shortcut::Undo),
        (true, true, "z") | (true, false, "y") => Some(Shortcut::Redo),
        (true, false, "e") => Some(Shortcut::ToggleArranging),
        (true, true, "r") => Some(Shortcut::Reset),
        (true, false, "h") => Some(Shortcut::Home),
        (true, false, "j") => Some(Shortcut::JoinRoom),
        (false, false, "escape") => Some(Shortcut::Escape),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: &str, command: bool, shift: bool) -> KeyPress {
        KeyPress {
            key: key.to_string(),
            command,
            shift,
            alt: false,
        }
    }

    #[test]
    fn the_usual_shortcuts_are_known() {
        assert_eq!(shortcut_for(&press("z", true, false)), Some(Shortcut::Undo));
        assert_eq!(shortcut_for(&press("Z", true, true)), Some(Shortcut::Redo));
        assert_eq!(shortcut_for(&press("y", true, false)), Some(Shortcut::Redo));
        assert_eq!(
            shortcut_for(&press("e", true, false)),
            Some(Shortcut::ToggleArranging)
        );
        assert_eq!(shortcut_for(&press("R", true, true)), Some(Shortcut::Reset));
        assert_eq!(shortcut_for(&press("h", true, false)), Some(Shortcut::Home));
        assert_eq!(
            shortcut_for(&press("j", true, false)),
            Some(Shortcut::JoinRoom)
        );
        assert_eq!(
            shortcut_for(&press("Escape", false, false)),
            Some(Shortcut::Escape)
        );
    }

    #[test]
    fn other_keys_do_nothing() {
        assert_eq!(shortcut_for(&press("z", false, false)), None);
        assert_eq!(shortcut_for(&press("r", true, false)), None);
    }
}
