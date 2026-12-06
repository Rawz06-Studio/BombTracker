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

    #[test]
    fn the_player_name_is_trimmed_and_cut() {
        let mut settings: Settings = Settings::standard();
        settings.set_player_name(&format!("  {}  ", "a".repeat(40)));
        assert_eq!(settings.player_name.chars().count(), MAX_PLAYER_NAME);
    }
}
