//! The messages of the WebSocket, as JSON.

use crate::state::{Change, RoomState};
use serde::{Deserialize, Serialize};

/// What a client sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ClientMessage {
    /// The first message: the client's protocol and tracker versions.
    Hello {
        protocol: u32,
        tracker: String,
    },
    /// Joins a room, or creates it with `initial` and `password`.
    Join {
        room: String,
        password: Option<String>,
        name: String,
        initial: RoomState,
        /// The title of the composition, shown in the list of open rooms:
        /// the server does not read packs (docs/06-architecture.md §6.3).
        #[serde(default)]
        title: String,
        /// Whether the room must exist, must not, or either.
        #[serde(default = "JoinMode::join_or_create")]
        mode: JoinMode,
    },
    /// Asks for the open rooms, between Hello and Join.
    ListRooms,
    Change {
        change: Change,
    },
}

/// What a Join expects of the room (docs/07-interface.md §3.6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JoinMode {
    /// Create room: refused if the room exists.
    Create,
    /// Join room: refused if the room does not exist.
    Join,
    /// Coming back to a room after a drop: created again if the server lost it.
    JoinOrCreate,
}

impl JoinMode {
    /// The mode of the clients that do not send one.
    pub fn join_or_create() -> JoinMode {
        JoinMode::JoinOrCreate
    }
}

/// Why the server refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Refusal {
    /// The client speaks another version of the protocol.
    VersionMismatch,
    WrongPassword,
    /// Too many wrong passwords: the connection closes.
    TooManyAttempts,
    /// The room name is empty or too long.
    InvalidRoom,
    /// The server holds as many rooms as it may.
    ServerFull,
    /// A message could not be read, or came before Hello and Join.
    BadMessage,
    /// The client sends faster than allowed.
    TooFast,
    /// Create room, but a room of that name is open.
    RoomExists,
    /// Join room, but no room of that name is open.
    NoSuchRoom,
}

/// One open room, as the home screen lists it. A room with a password
/// shows neither its participants nor its title.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoomSummary {
    pub name: String,
    pub protected: bool,
    pub participants: Option<u32>,
    pub title: Option<String>,
}

/// What the server sends.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum ServerMessage {
    /// Hello accepted; `connection` identifies this client in `Update`.
    Welcome {
        connection: u64,
        protocol: u32,
    },
    Refused {
        reason: Refusal,
    },
    /// The whole room, after Join.
    Snapshot {
        room: String,
        state: RoomState,
        revision: u64,
        participants: Vec<String>,
    },
    /// One change, numbered; `origin` is the connection that made it.
    Update {
        change: Change,
        revision: u64,
        origin: u64,
    },
    /// The names of the people in the room, after someone joins or leaves.
    Participants {
        names: Vec<String>,
    },
    /// The room was deleted after a long time without activity.
    Closed,
    /// The answer to ListRooms, sorted by name.
    Rooms {
        rooms: Vec<RoomSummary>,
    },
}

impl ClientMessage {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Option<ClientMessage> {
        serde_json::from_str(text).ok()
    }
}

impl ServerMessage {
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Option<ServerMessage> {
        serde_json::from_str(text).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::ItemData;

    #[test]
    fn messages_read_back_from_json() {
        let message = ServerMessage::Update {
            change: Change::Item {
                item: "oot/bow".to_string(),
                state: Some(ItemData {
                    progress: 1,
                    marks: vec![2],
                }),
            },
            revision: 4,
            origin: 7,
        };

        let json = message.to_json();

        assert!(json.starts_with(r#"{"t":"update""#));
        assert_eq!(ServerMessage::from_json(&json), Some(message));
    }

    #[test]
    fn an_older_join_reads_with_an_empty_title_and_join_or_create() {
        let written = ClientMessage::Join {
            room: "race".to_string(),
            password: None,
            name: "Link".to_string(),
            initial: RoomState::empty(),
            title: "OoT".to_string(),
            mode: JoinMode::JoinOrCreate,
        }
        .to_json();
        let json = written
            .replace(r#","title":"OoT""#, "")
            .replace(r#","mode":"joinOrCreate""#, "");

        let message = ClientMessage::from_json(&json);

        assert!(matches!(
            message,
            Some(ClientMessage::Join { title, mode: JoinMode::JoinOrCreate, .. }) if title.is_empty()
        ));
    }

    #[test]
    fn list_rooms_is_a_bare_tag() {
        assert_eq!(ClientMessage::ListRooms.to_json(), r#"{"t":"listRooms"}"#);
    }

    #[test]
    fn unreadable_messages_are_none() {
        assert_eq!(ClientMessage::from_json("{\"t\":\"dance\"}"), None);
    }
}
