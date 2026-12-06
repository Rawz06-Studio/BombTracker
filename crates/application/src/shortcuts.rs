//! Keyboard shortcuts (docs/07-interface.md §4). The engine decides what a key
//! does; the host only carries it out, for example by asking a confirmation.
//! The player can change the keys in the settings (docs/07-interface.md §3.8).

use std::fmt;

/// A key pressed with its modifiers. `key` is the key's value, such as "z"
/// or "Escape". `command` is Ctrl, or Cmd on macOS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPress {
    pub key: String,
    pub command: bool,
    pub shift: bool,
    pub alt: bool,
}

impl KeyPress {
    /// The same press with a lowercase key, so that Shift+Z and Shift+z match.
    fn normalized(&self) -> KeyPress {
        KeyPress {
            key: self.key.to_lowercase(),
            command: self.command,
            shift: self.shift,
            alt: self.alt,
        }
    }

    /// A press of a modifier alone, such as "Shift", cannot be a shortcut.
    fn is_modifier_alone(&self) -> bool {
        MODIFIER_KEYS.contains(&self.key.as_str())
    }
}

/// The values of the keys that only modify other keys.
const MODIFIER_KEYS: [&str; 7] = [
    "Control", "Shift", "Alt", "Meta", "AltGraph", "CapsLock", "OS",
];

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
    /// Move the tracker into a small window of its own (browser only).
    PopOut,
}

/// Every shortcut, in the order of the settings screen.
pub const ALL_SHORTCUTS: [Shortcut; 8] = [
    Shortcut::Escape,
    Shortcut::Undo,
    Shortcut::Redo,
    Shortcut::ToggleArranging,
    Shortcut::Reset,
    Shortcut::JoinRoom,
    Shortcut::PopOut,
    Shortcut::Home,
];

impl Shortcut {
    /// What the settings screen calls it.
    pub fn label(self) -> &'static str {
        match self {
            Shortcut::Undo => "Undo",
            Shortcut::Redo => "Redo",
            Shortcut::ToggleArranging => "Arrange layouts",
            Shortcut::Reset => "Reset",
            Shortcut::Escape => "Show the toolbar, close",
            Shortcut::Home => "Home",
            Shortcut::JoinRoom => "Join a room",
            Shortcut::PopOut => "Small window (browser)",
        }
    }
}

/// Why a key cannot be given to a shortcut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindError {
    /// The key is a modifier alone, such as Shift.
    ModifierAlone,
    /// Another shortcut already uses the key.
    Taken(Shortcut),
}

impl fmt::Display for BindError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BindError::ModifierAlone => write!(formatter, "press a key with the modifiers"),
            BindError::Taken(other) => write!(formatter, "this key is used by “{}”", other.label()),
        }
    }
}

/// The keys of every shortcut. A shortcut may have several keys, such as
/// Ctrl+Shift+Z and Ctrl+Y for Redo, or none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bindings {
    keys: Vec<(Shortcut, KeyPress)>,
}

fn press(key: &str, command: bool, shift: bool) -> KeyPress {
    KeyPress {
        key: key.to_string(),
        command,
        shift,
        alt: false,
    }
}

impl Bindings {
    /// The keys of docs/07-interface.md §4.
    pub fn standard() -> Bindings {
        Bindings {
            keys: vec![
                (Shortcut::Escape, press("escape", false, false)),
                (Shortcut::Undo, press("z", true, false)),
                (Shortcut::Redo, press("z", true, true)),
                (Shortcut::Redo, press("y", true, false)),
                (Shortcut::ToggleArranging, press("e", true, false)),
                (Shortcut::Reset, press("r", true, true)),
                (Shortcut::JoinRoom, press("j", true, false)),
                (Shortcut::Home, press("h", true, false)),
                (Shortcut::PopOut, press("l", true, false)),
            ],
        }
    }

    /// Bindings read from the settings. Keys that cannot be shortcuts, or
    /// that an earlier entry already uses, are skipped.
    pub fn from_entries(entries: Vec<(Shortcut, KeyPress)>) -> Bindings {
        let mut bindings: Bindings = Bindings { keys: Vec::new() };
        for (shortcut, key) in entries {
            if !key.is_modifier_alone() && bindings.shortcut_for(&key).is_none() {
                bindings.keys.push((shortcut, key.normalized()));
            }
        }
        bindings
    }

    /// Gives `shortcut` its standard keys that no other shortcut uses: for a
    /// shortcut added after the player's bindings were saved.
    pub fn add_standard_keys(&mut self, shortcut: Shortcut) {
        let standard: Bindings = Bindings::standard();
        for key in standard.keys_of(shortcut) {
            if self.shortcut_for(key).is_none() {
                self.keys.push((shortcut, key.clone()));
            }
        }
    }

    pub fn entries(&self) -> &[(Shortcut, KeyPress)] {
        &self.keys
    }

    /// The keys of `shortcut`, in order.
    pub fn keys_of(&self, shortcut: Shortcut) -> Vec<&KeyPress> {
        self.keys
            .iter()
            .filter(|(bound, _)| *bound == shortcut)
            .map(|(_, key)| key)
            .collect()
    }

    /// The shortcut of `pressed`, if it has one.
    pub fn shortcut_for(&self, pressed: &KeyPress) -> Option<Shortcut> {
        let wanted: KeyPress = pressed.normalized();
        self.keys
            .iter()
            .find(|(_, key)| *key == wanted)
            .map(|(shortcut, _)| *shortcut)
    }

    /// Gives `shortcut` the single key `pressed`, in place of its keys.
    pub fn bind(&mut self, shortcut: Shortcut, pressed: &KeyPress) -> Result<(), BindError> {
        if pressed.is_modifier_alone() {
            return Err(BindError::ModifierAlone);
        }
        match self.shortcut_for(pressed) {
            Some(other) if other != shortcut => return Err(BindError::Taken(other)),
            Some(_) | None => {}
        }
        self.keys.retain(|(bound, _)| *bound != shortcut);
        self.keys.push((shortcut, pressed.normalized()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_shortcut_gets_its_standard_key_when_free() {
        let mut bindings: Bindings =
            Bindings::from_entries(vec![(Shortcut::Home, press("h", true, false))]);

        bindings.add_standard_keys(Shortcut::PopOut);
        bindings.add_standard_keys(Shortcut::Home);

        assert_eq!(
            bindings.shortcut_for(&press("l", true, false)),
            Some(Shortcut::PopOut)
        );
        assert_eq!(bindings.keys_of(Shortcut::Home).len(), 1);
    }

    #[test]
    fn the_usual_shortcuts_are_known() {
        let bindings: Bindings = Bindings::standard();
        let find = |key: &str, command: bool, shift: bool| {
            bindings.shortcut_for(&press(key, command, shift))
        };
        assert_eq!(find("z", true, false), Some(Shortcut::Undo));
        assert_eq!(find("Z", true, true), Some(Shortcut::Redo));
        assert_eq!(find("y", true, false), Some(Shortcut::Redo));
        assert_eq!(find("e", true, false), Some(Shortcut::ToggleArranging));
        assert_eq!(find("R", true, true), Some(Shortcut::Reset));
        assert_eq!(find("h", true, false), Some(Shortcut::Home));
        assert_eq!(find("j", true, false), Some(Shortcut::JoinRoom));
        assert_eq!(find("l", true, false), Some(Shortcut::PopOut));
        assert_eq!(find("Escape", false, false), Some(Shortcut::Escape));
    }

    #[test]
    fn other_keys_do_nothing() {
        let bindings: Bindings = Bindings::standard();
        assert_eq!(bindings.shortcut_for(&press("z", false, false)), None);
        assert_eq!(bindings.shortcut_for(&press("r", true, false)), None);
        let mut with_alt: KeyPress = press("z", true, false);
        with_alt.alt = true;
        assert_eq!(bindings.shortcut_for(&with_alt), None);
    }

    #[test]
    fn a_new_key_replaces_every_key_of_the_shortcut() {
        let mut bindings: Bindings = Bindings::standard();
        assert_eq!(
            bindings.bind(Shortcut::Redo, &press("F2", false, false)),
            Ok(())
        );
        assert_eq!(
            bindings.keys_of(Shortcut::Redo),
            vec![&press("f2", false, false)]
        );
        assert_eq!(bindings.shortcut_for(&press("y", true, false)), None);
        assert_eq!(
            bindings.shortcut_for(&press("F2", false, false)),
            Some(Shortcut::Redo)
        );
    }

    #[test]
    fn a_key_used_elsewhere_is_refused() {
        let mut bindings: Bindings = Bindings::standard();
        assert_eq!(
            bindings.bind(Shortcut::Home, &press("z", true, false)),
            Err(BindError::Taken(Shortcut::Undo))
        );
        assert_eq!(
            bindings.bind(Shortcut::Home, &press("Shift", false, true)),
            Err(BindError::ModifierAlone)
        );
        assert_eq!(bindings, Bindings::standard());
    }

    #[test]
    fn saved_keys_are_read_back_without_conflicts() {
        let bindings: Bindings = Bindings::from_entries(vec![
            (Shortcut::Undo, press("U", true, false)),
            (Shortcut::Redo, press("u", true, false)),
            (Shortcut::Home, press("Control", true, false)),
        ]);
        assert_eq!(
            bindings.entries(),
            &[(Shortcut::Undo, press("u", true, false))]
        );
    }
}
