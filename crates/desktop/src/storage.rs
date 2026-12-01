//! Where the desktop app keeps the session and the presets the player saves.

use std::fs;
use std::path::PathBuf;

/// The folders of the player's data.
pub struct Storage {
    /// The app's own data folder: the last session.
    pub data: PathBuf,
    /// `Documents/RawZTracker/presets`: presets saved from the app.
    pub presets: PathBuf,
}

/// The file of the last session.
const SESSION_FILE: &str = "session.json";

impl Storage {
    pub fn load_session(&self) -> Result<Option<String>, String> {
        let path: PathBuf = self.data.join(SESSION_FILE);
        if !path.is_file() {
            return Ok(None);
        }
        fs::read_to_string(&path)
            .map(Some)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))
    }

    pub fn save_session(&self, content: &str) -> Result<(), String> {
        fs::create_dir_all(&self.data).map_err(|error| error.to_string())?;
        let path: PathBuf = self.data.join(SESSION_FILE);
        fs::write(&path, content)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))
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
}
