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
    },
    Change {
        change: Change,
    },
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
    fn unreadable_messages_are_none() {
        assert_eq!(ClientMessage::from_json("{\"t\":\"dance\"}"), None);
    }
}
