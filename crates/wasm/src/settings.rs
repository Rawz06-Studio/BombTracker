//! Converts the settings to their saved form and back (docs/07-interface.md §3.8).

use crate::dto::{
    KeyInput, SettingsSave, ShortcutEntryView, ShortcutKeySave, ShortcutName, WindowPlaceView,
};
use tracker_application::settings::{ServerAddress, Settings, StoreAddress, WindowPlace};
use tracker_application::shortcuts::{ALL_SHORTCUTS, Bindings, KeyPress, Shortcut};

/// The version of the settings format; increase it when the format changes.
pub const SETTINGS_VERSION: u32 = 2;
/// The shortcuts each version added, with their standard keys for older saves.
const SHORTCUTS_ADDED_IN_2: [Shortcut; 1] = [Shortcut::PopOut];

pub fn save(settings: &Settings) -> SettingsSave {
    SettingsSave {
        version: SETTINGS_VERSION,
        player_name: settings.player_name.clone(),
        server: settings
            .server
            .as_ref()
            .map(|server| server.as_str().to_string()),
        store: settings
            .store
            .as_ref()
            .map(|store| store.as_str().to_string()),
        shortcuts: settings
            .bindings
            .entries()
            .iter()
            .map(|(shortcut, key)| ShortcutKeySave {
                shortcut: shortcut_name(*shortcut),
                key: key_input(key),
            })
            .collect(),
        always_on_top: settings.always_on_top,
        window: settings.window.map(window_view),
        tracker_window: settings.tracker_window.map(window_view),
        check_updates: settings.check_updates,
        toolbar_on_hover: settings.toolbar_on_hover,
    }
}

pub fn window_view(place: WindowPlace) -> WindowPlaceView {
    WindowPlaceView {
        x: place.x,
        y: place.y,
        width: place.width,
        height: place.height,
    }
}

pub fn window_place(view: WindowPlaceView) -> WindowPlace {
    WindowPlace {
        x: view.x,
        y: view.y,
        width: view.width,
        height: view.height,
    }
}

/// The settings of a save; what cannot be read is left at its standard value.
pub fn settings(saved: SettingsSave) -> Settings {
    let mut settings: Settings = Settings::standard();
    settings.set_player_name(&saved.player_name);
    settings.server = saved
        .server
        .and_then(|server| ServerAddress::parse(&server).ok());
    settings.store = saved
        .store
        .and_then(|store| StoreAddress::parse(&store).ok());
    settings.bindings = Bindings::from_entries(
        saved
            .shortcuts
            .into_iter()
            .map(|entry| (shortcut(entry.shortcut), key_press(entry.key)))
            .collect(),
    );
    if saved.version < 2 {
        for added in SHORTCUTS_ADDED_IN_2 {
            settings.bindings.add_standard_keys(added);
        }
    }
    settings.always_on_top = saved.always_on_top;
    settings.window = saved.window.map(window_place);
    settings.tracker_window = saved.tracker_window.map(window_place);
    settings.check_updates = saved.check_updates;
    settings.toolbar_on_hover = saved.toolbar_on_hover;
    settings
}

/// Every shortcut with its keys, for the settings screen.
pub fn shortcut_list(bindings: &Bindings) -> Vec<ShortcutEntryView> {
    ALL_SHORTCUTS
        .iter()
        .map(|shortcut| ShortcutEntryView {
            shortcut: shortcut_name(*shortcut),
            label: shortcut.label().to_string(),
            keys: bindings
                .keys_of(*shortcut)
                .into_iter()
                .map(key_input)
                .collect(),
        })
        .collect()
}

pub fn key_press(key: KeyInput) -> KeyPress {
    KeyPress {
        key: key.key,
        command: key.command,
        shift: key.shift,
        alt: key.alt,
    }
}

fn key_input(key: &KeyPress) -> KeyInput {
    KeyInput {
        key: key.key.clone(),
        command: key.command,
        shift: key.shift,
        alt: key.alt,
    }
}

pub fn shortcut_name(shortcut: Shortcut) -> ShortcutName {
    match shortcut {
        Shortcut::Undo => ShortcutName::Undo,
        Shortcut::Redo => ShortcutName::Redo,
        Shortcut::ToggleArranging => ShortcutName::ToggleArranging,
        Shortcut::Reset => ShortcutName::Reset,
        Shortcut::Escape => ShortcutName::Escape,
        Shortcut::Home => ShortcutName::Home,
        Shortcut::JoinRoom => ShortcutName::JoinRoom,
        Shortcut::PopOut => ShortcutName::PopOut,
    }
}

pub fn shortcut(name: ShortcutName) -> Shortcut {
    match name {
        ShortcutName::Undo => Shortcut::Undo,
        ShortcutName::Redo => Shortcut::Redo,
        ShortcutName::ToggleArranging => Shortcut::ToggleArranging,
        ShortcutName::Reset => Shortcut::Reset,
        ShortcutName::Escape => Shortcut::Escape,
        ShortcutName::Home => Shortcut::Home,
        ShortcutName::JoinRoom => Shortcut::JoinRoom,
        ShortcutName::PopOut => Shortcut::PopOut,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_read_back_as_saved() {
        let mut original: Settings = Settings::standard();
        original.set_player_name("RawZ06");
        original.set_server("ws://localhost:3000/ws").unwrap();
        original
            .set_store("https://github.com/someone/BombTracker-packs")
            .unwrap();
        let home: KeyPress = KeyPress {
            key: "F1".to_string(),
            command: false,
            shift: false,
            alt: false,
        };
        original.bindings.bind(Shortcut::Home, &home).unwrap();
        original.always_on_top = true;
        original.check_updates = false;
        original.toolbar_on_hover = false;
        original.window = Some(WindowPlace {
            x: -20,
            y: 40,
            width: 300,
            height: 320,
        });
        original.tracker_window = Some(WindowPlace {
            x: 1500,
            y: 10,
            width: 335,
            height: 433,
        });
        assert_eq!(settings(save(&original)), original);
    }

    #[test]
    fn a_wrong_server_in_a_save_is_the_official_one() {
        let mut saved: SettingsSave = save(&Settings::standard());
        saved.server = Some("nowhere".to_string());
        assert_eq!(settings(saved).server, None);
    }

    #[test]
    fn a_wrong_store_in_a_save_is_the_official_one() {
        let mut saved: SettingsSave = save(&Settings::standard());
        saved.store = Some("nowhere".to_string());
        assert_eq!(settings(saved).store, None);
    }
}
