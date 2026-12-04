//! Where the desktop app keeps the sessions and the presets the player saves.

use std::fs;
use std::path::PathBuf;

/// The folders of the player's data.
pub struct Storage {
    /// The app's own data folder: the recent sessions.
    pub data: PathBuf,
    /// `Documents/RawZTracker/presets`: presets saved from the app.
    pub presets: PathBuf,
}

/// The list of the recent sessions, in `data`.
const RECENT_FILE: &str = "recent.json";

/// The player's settings, in `data`.
const SETTINGS_FILE: &str = "settings.json";

/// The folder of the saved sessions, one file per session, in `data`.
const SESSIONS_FOLDER: &str = "sessions";

impl Storage {
    pub fn load_recent(&self) -> Result<Option<String>, String> {
        read_if_present(self.data.join(RECENT_FILE))
    }

    pub fn save_recent(&self, content: &str) -> Result<(), String> {
        write(&self.data, RECENT_FILE, content)
    }

    pub fn load_settings(&self) -> Result<Option<String>, String> {
        read_if_present(self.data.join(SETTINGS_FILE))
    }

    pub fn save_settings(&self, content: &str) -> Result<(), String> {
        write(&self.data, SETTINGS_FILE, content)
    }

    pub fn load_session(&self, id: &str) -> Result<Option<String>, String> {
        let file: String = session_file(id)?;
        read_if_present(self.data.join(SESSIONS_FOLDER).join(file))
    }

    pub fn save_session(&self, id: &str, content: &str) -> Result<(), String> {
        let file: String = session_file(id)?;
        write(&self.data.join(SESSIONS_FOLDER), &file, content)
    }

    /// Deletes a session the home screen no longer lists.
    pub fn delete_session(&self, id: &str) -> Result<(), String> {
        let path: PathBuf = self.data.join(SESSIONS_FOLDER).join(session_file(id)?);
        if !path.is_file() {
            return Ok(());
        }
        fs::remove_file(&path).map_err(|error| format!("cannot delete {}: {error}", path.display()))
    }

    /// Writes a preset file and returns where it went.
    pub fn save_preset(&self, name: &str, content: &str) -> Result<String, String> {
        fs::create_dir_all(&self.presets).map_err(|error| error.to_string())?;
        let path: PathBuf = self.presets.join(format!("{}.yaml", file_name(name)));
        fs::write(&path, content)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        Ok(path.to_string_lossy().to_string())
    }
}

fn read_if_present(path: PathBuf) -> Result<Option<String>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    fs::read_to_string(&path)
        .map(Some)
        .map_err(|error| format!("cannot read {}: {error}", path.display()))
}

fn write(folder: &PathBuf, file: &str, content: &str) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let path: PathBuf = folder.join(file);
    fs::write(&path, content).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

/// The file of the session `id`. The id comes from the web app: only letters,
/// digits and dashes are accepted, so that it cannot reach another folder.
fn session_file(id: &str) -> Result<String, String> {
    let is_safe: bool = !id.is_empty()
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-');
    if is_safe {
        Ok(format!("{id}.json"))
    } else {
        Err(format!("invalid session id `{id}`"))
    }
}

/// `My race!` becomes `my-race`: a name that is also a valid identifier.
fn file_name(name: &str) -> String {
    let mut result: String = String::new();
    for character in name.chars() {
        if character.is_ascii_alphanumeric() {
            result.push(character.to_ascii_lowercase());
        } else if !result.ends_with('-') && !result.is_empty() {
            result.push('-');
        }
    }
    let trimmed: &str = result.trim_end_matches('-');
    if trimmed.is_empty() {
        "preset".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_names_become_identifiers() {
        assert_eq!(file_name("My race!"), "my-race");
        assert_eq!(file_name("  Keysanity 2 "), "keysanity-2");
        assert_eq!(file_name("???"), "preset");
    }

    #[test]
    fn session_ids_cannot_leave_the_folder() {
        assert_eq!(session_file("s-1712-ab"), Ok("s-1712-ab.json".to_string()));
        assert!(session_file("../recent").is_err());
        assert!(session_file("a/b").is_err());
        assert!(session_file("").is_err());
    }

    #[test]
    fn sessions_are_kept_by_id() {
        let folder: PathBuf =
            std::env::temp_dir().join(format!("rawztracker-{}", std::process::id()));
        let storage: Storage = Storage {
            data: folder.clone(),
            presets: folder.join("presets"),
        };
        assert_eq!(storage.load_session("one"), Ok(None));
        storage.save_session("one", "{}").unwrap();
        assert_eq!(storage.load_session("one"), Ok(Some("{}".to_string())));
        storage.delete_session("one").unwrap();
        assert_eq!(storage.load_session("one"), Ok(None));
        fs::remove_dir_all(&folder).unwrap();
    }
}
