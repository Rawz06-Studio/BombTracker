//! The player's settings (docs/07-interface.md §3.8).

use crate::shortcuts::Bindings;
use std::fmt;

/// The address of a self-hosted room server, such as `wss://rooms.example.org/ws`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerAddress(String);

/// Why an address cannot be a room server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServerAddressError {
    /// Rooms talk through a WebSocket: `ws://` or `wss://`.
    NotWebSocket,
    /// Nothing after the scheme.
    NoHost,
    /// Spaces cannot be in an address.
    HasSpaces,
}

impl fmt::Display for ServerAddressError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ServerAddressError::NotWebSocket => {
                write!(formatter, "the address starts with ws:// or wss://")
            }
            ServerAddressError::NoHost => write!(formatter, "the address needs a server name"),
            ServerAddressError::HasSpaces => write!(formatter, "the address cannot have spaces"),
        }
    }
}

impl ServerAddress {
    pub fn parse(written: &str) -> Result<ServerAddress, ServerAddressError> {
        let address: &str = written.trim();
        if address.contains(char::is_whitespace) {
            return Err(ServerAddressError::HasSpaces);
        }
        let rest: &str = address
            .strip_prefix("wss://")
            .or_else(|| address.strip_prefix("ws://"))
            .ok_or(ServerAddressError::NotWebSocket)?;
        if rest.is_empty() || rest.starts_with('/') {
            return Err(ServerAddressError::NoHost);
        }
        Ok(ServerAddress(address.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Where a pack store is served: the folder of its `index.json`, ending with
/// `/`, such as `https://someone.github.io/BombTracker-packs/`
/// (docs/06-architecture.md §8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreAddress(String);

/// Why an address cannot be a pack store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreAddressError {
    /// The store is a web site: `https://` (or `http://` for a local test).
    NotWeb,
    /// Nothing after the scheme.
    NoHost,
    /// Spaces cannot be in an address.
    HasSpaces,
    /// A GitHub address names the owner and the repository.
    NotRepository,
}

impl fmt::Display for StoreAddressError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreAddressError::NotWeb => {
                write!(formatter, "the address starts with https://")
            }
            StoreAddressError::NoHost => write!(formatter, "the address needs a server name"),
            StoreAddressError::HasSpaces => write!(formatter, "the address cannot have spaces"),
            StoreAddressError::NotRepository => write!(
                formatter,
                "a GitHub address is github.com/<owner>/<repository>"
            ),
        }
    }
}

/// The hosts of a GitHub repository page, rather than of its published site.
const GITHUB_HOSTS: [&str; 2] = ["github.com", "www.github.com"];

impl StoreAddress {
    /// Reads the address of a store, or of the GitHub repository that
    /// publishes it: a repository is served by GitHub Pages at
    /// `https://<owner>.github.io/<repository>/`, so players can paste the
    /// link of a fork as it is.
    pub fn parse(written: &str) -> Result<StoreAddress, StoreAddressError> {
        let address: &str = written.trim();
        if address.contains(char::is_whitespace) {
            return Err(StoreAddressError::HasSpaces);
        }
        let (scheme, rest): (&str, &str) = if let Some(rest) = address.strip_prefix("https://") {
            ("https://", rest)
        } else if let Some(rest) = address.strip_prefix("http://") {
            ("http://", rest)
        } else {
            return Err(StoreAddressError::NotWeb);
        };
        if rest.is_empty() || rest.starts_with('/') {
            return Err(StoreAddressError::NoHost);
        }
        let (host, path): (&str, &str) = rest.split_once('/').unwrap_or((rest, ""));
        if GITHUB_HOSTS.contains(&host.to_lowercase().as_str()) {
            return StoreAddress::from_repository(path);
        }
        Ok(StoreAddress(folder_of(&format!("{scheme}{rest}"))))
    }

    /// The GitHub Pages site of `owner/repository[/…]`.
    fn from_repository(path: &str) -> Result<StoreAddress, StoreAddressError> {
        let mut parts = path.split('/').filter(|part| !part.is_empty());
        let (owner, repository): (&str, &str) = match (parts.next(), parts.next()) {
            (Some(owner), Some(repository)) => (owner, repository),
            (Some(_), None) | (None, Some(_)) | (None, None) => {
                return Err(StoreAddressError::NotRepository);
            }
        };
        // Host names ignore case; GitHub Pages keeps the repository's case in the path.
        let site: String = format!("{}.github.io", owner.to_lowercase());
        let name: &str = repository.strip_suffix(".git").unwrap_or(repository);
        // A repository named after the site is served at its root.
        if name.to_lowercase() == site {
            return Ok(StoreAddress(format!("https://{site}/")));
        }
        Ok(StoreAddress(format!("https://{site}/{name}/")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The folder of a store address: without `index.json` if it was pasted, and
/// ending with `/`, so that files of the store are found under it.
fn folder_of(address: &str) -> String {
    let folder: &str = address.strip_suffix("index.json").unwrap_or(address);
    if folder.ends_with('/') {
        folder.to_string()
    } else {
        format!("{folder}/")
    }
}

/// Where the desktop window is on the screen and how big it is, in pixels of
/// the screen (docs/07-interface.md §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPlace {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// The longest name shown in rooms, in characters.
pub const MAX_PLAYER_NAME: usize = 32;

/// Everything the player can set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The name shown to the others in a room; may be empty.
    pub player_name: String,
    /// A self-hosted room server, or `None` for the official one.
    pub server: Option<ServerAddress>,
    /// An unofficial pack store, or `None` for the official one.
    pub store: Option<StoreAddress>,
    pub bindings: Bindings,
    /// Whether the desktop window stays above the others.
    pub always_on_top: bool,
    /// Where the desktop window was last on the home screen, to open it there
    /// again.
    pub window: Option<WindowPlace>,
    /// Where the player last put a tracker: the next tracker opens there.
    /// Only the position counts, the tracker gives the size.
    pub tracker_window: Option<WindowPlace>,
    /// Whether the desktop app looks for a newer version when it starts.
    pub check_updates: bool,
    /// Whether the toolbar of the tracker shows when the pointer reaches the
    /// top of the window; Escape shows it in both cases.
    pub toolbar_on_hover: bool,
}

impl Settings {
    /// The settings of a new installation.
    pub fn standard() -> Settings {
        Settings {
            player_name: String::new(),
            server: None,
            store: None,
            bindings: Bindings::standard(),
            always_on_top: false,
            window: None,
            tracker_window: None,
            check_updates: true,
            toolbar_on_hover: true,
        }
    }

    /// Keeps the name without its outer spaces, cut to [`MAX_PLAYER_NAME`].
    pub fn set_player_name(&mut self, name: &str) {
        self.player_name = name.trim().chars().take(MAX_PLAYER_NAME).collect();
    }

    /// An empty address goes back to the official server.
    pub fn set_server(&mut self, written: &str) -> Result<(), ServerAddressError> {
        self.server = if written.trim().is_empty() {
            None
        } else {
            Some(ServerAddress::parse(written)?)
        };
        Ok(())
    }

    /// An empty address goes back to the official store.
    pub fn set_store(&mut self, written: &str) -> Result<(), StoreAddressError> {
        self.store = if written.trim().is_empty() {
            None
        } else {
            Some(StoreAddress::parse(written)?)
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_server_is_a_websocket_address() {
        assert_eq!(
            ServerAddress::parse(" wss://rooms.example.org/ws ")
                .unwrap()
                .as_str(),
            "wss://rooms.example.org/ws"
        );
        assert!(ServerAddress::parse("ws://localhost:3000/ws").is_ok());
        assert_eq!(
            ServerAddress::parse("https://example.org"),
            Err(ServerAddressError::NotWebSocket)
        );
        assert_eq!(
            ServerAddress::parse("wss://"),
            Err(ServerAddressError::NoHost)
        );
        assert_eq!(
            ServerAddress::parse("wss://my server"),
            Err(ServerAddressError::HasSpaces)
        );
    }

    #[test]
    fn an_empty_address_is_the_official_server() {
        let mut settings: Settings = Settings::standard();
        settings.set_server("ws://localhost:3000/ws").unwrap();
        settings.set_server("  ").unwrap();
        assert_eq!(settings.server, None);
    }

    #[test]
    fn a_wrong_address_keeps_the_previous_one() {
        let mut settings: Settings = Settings::standard();
        settings.set_server("ws://localhost:3000/ws").unwrap();
        assert!(settings.set_server("localhost").is_err());
        assert_eq!(
            settings.server.as_ref().map(ServerAddress::as_str),
            Some("ws://localhost:3000/ws")
        );
    }

    fn store(written: &str) -> Result<String, StoreAddressError> {
        StoreAddress::parse(written).map(|address| address.as_str().to_string())
    }

    #[test]
    fn a_store_is_the_folder_of_its_index() {
        assert_eq!(
            store(" https://someone.github.io/BombTracker-packs "),
            Ok("https://someone.github.io/BombTracker-packs/".to_string())
        );
        assert_eq!(
            store("https://someone.github.io/BombTracker-packs/index.json"),
            Ok("https://someone.github.io/BombTracker-packs/".to_string())
        );
        assert_eq!(
            store("http://localhost:8080"),
            Ok("http://localhost:8080/".to_string())
        );
    }

    #[test]
    fn a_github_repository_is_its_pages_site() {
        assert_eq!(
            store("https://github.com/Some-One/BombTracker-packs"),
            Ok("https://some-one.github.io/BombTracker-packs/".to_string())
        );
        assert_eq!(
            store("https://www.github.com/someone/my-packs.git"),
            Ok("https://someone.github.io/my-packs/".to_string())
        );
        assert_eq!(
            store("https://github.com/someone/my-packs/tree/main/packs"),
            Ok("https://someone.github.io/my-packs/".to_string())
        );
        assert_eq!(
            store("https://github.com/Someone/someone.github.io"),
            Ok("https://someone.github.io/".to_string())
        );
    }

    #[test]
    fn a_wrong_store_is_refused_with_its_reason() {
        assert_eq!(
            store("github.com/someone/packs"),
            Err(StoreAddressError::NotWeb)
        );
        assert_eq!(store("https://"), Err(StoreAddressError::NoHost));
        assert_eq!(store("https://my store"), Err(StoreAddressError::HasSpaces));
        assert_eq!(
            store("https://github.com/someone"),
            Err(StoreAddressError::NotRepository)
        );
    }

    #[test]
    fn an_empty_store_is_the_official_one() {
        let mut settings: Settings = Settings::standard();
        settings
            .set_store("https://github.com/someone/packs")
            .unwrap();
        assert!(settings.set_store("ftp://nowhere").is_err());
        assert!(settings.store.is_some());
        settings.set_store(" ").unwrap();
        assert_eq!(settings.store, None);
    }

    #[test]
    fn the_player_name_is_trimmed_and_cut() {
        let mut settings: Settings = Settings::standard();
        settings.set_player_name(&format!("  {}  ", "a".repeat(40)));
        assert_eq!(settings.player_name.chars().count(), MAX_PLAYER_NAME);
    }
}
