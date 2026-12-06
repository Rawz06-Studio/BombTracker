//! Rooms over real websockets: two trackers share one state.

// Tests may stop on unexpected network errors (docs/03-rules.md §3).
#![allow(clippy::unwrap_used)]

use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};
use tracker_protocol::PROTOCOL_VERSION;
use tracker_protocol::message::{ClientMessage, JoinMode, Refusal, RoomSummary, ServerMessage};
use tracker_protocol::state::{Change, ItemData, RoomState};
use tracker_server::hub::Hub;

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn start_server() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = tracker_server::app(Arc::new(Hub::new(10)), None);
    tokio::spawn(async move { tracker_server::serve(listener, app).await.unwrap() });
    format!("ws://{address}/ws")
}

async fn send(socket: &mut Socket, message: ClientMessage) {
    socket
        .send(Message::Text(message.to_json().into()))
        .await
        .unwrap();
}

async fn receive(socket: &mut Socket) -> ServerMessage {
    loop {
        match socket.next().await.unwrap().unwrap() {
            Message::Text(text) => return ServerMessage::from_json(&text).unwrap(),
            Message::Close(_) => panic!("the server closed the socket"),
            Message::Binary(_) | Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {}
        }
    }
}

/// Receives until a message that is not a participant list.
async fn receive_skipping_participants(socket: &mut Socket) -> ServerMessage {
    loop {
        let message = receive(socket).await;
        if !matches!(message, ServerMessage::Participants { .. }) {
            return message;
        }
    }
}

async fn hello(url: &str, protocol: u32) -> (Socket, ServerMessage) {
    let (mut socket, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    send(
        &mut socket,
        ClientMessage::Hello {
            protocol,
            tracker: "test".to_string(),
        },
    )
    .await;
    let answer = receive(&mut socket).await;
    (socket, answer)
}

fn join_message(room: &str, password: Option<&str>, name: &str) -> ClientMessage {
    ClientMessage::Join {
        room: room.to_string(),
        password: password.map(str::to_string),
        name: name.to_string(),
        initial: RoomState::empty(),
        title: "OoT 64".to_string(),
        mode: JoinMode::JoinOrCreate,
    }
}

fn bow() -> Change {
    Change::Item {
        item: "oot/bow".to_string(),
        state: Some(ItemData {
            progress: 1,
            marks: Vec::new(),
        }),
    }
}

#[tokio::test]
async fn two_trackers_share_their_changes() {
    let url = start_server().await;
    let (mut first, _) = hello(&url, PROTOCOL_VERSION).await;
    let (mut second, _) = hello(&url, PROTOCOL_VERSION).await;
    send(&mut first, join_message("race", None, "Link")).await;
    receive_skipping_participants(&mut first).await;
    send(&mut second, join_message("Race", None, "Zelda")).await;
    let ServerMessage::Snapshot { participants, .. } =
        receive_skipping_participants(&mut second).await
    else {
        panic!("joining gives a snapshot");
    };

    send(&mut first, ClientMessage::Change { change: bow() }).await;
    let update = receive_skipping_participants(&mut second).await;

    assert_eq!(participants, vec!["Link".to_string(), "Zelda".to_string()]);
    let ServerMessage::Update {
        change, revision, ..
    } = update
    else {
        panic!("the change reaches the other tracker");
    };
    assert_eq!(change, bow());
    assert_eq!(revision, 1);
}

#[tokio::test]
async fn open_rooms_are_listed_before_joining() {
    let url = start_server().await;
    let (mut owner, _) = hello(&url, PROTOCOL_VERSION).await;
    send(&mut owner, join_message("race", None, "Link")).await;
    receive_skipping_participants(&mut owner).await;
    let (mut visitor, _) = hello(&url, PROTOCOL_VERSION).await;

    send(&mut visitor, ClientMessage::ListRooms).await;
    let listed = receive(&mut visitor).await;
    send(&mut visitor, join_message("race", None, "Zelda")).await;
    let joined = receive_skipping_participants(&mut visitor).await;

    assert_eq!(
        listed,
        ServerMessage::Rooms {
            rooms: vec![RoomSummary {
                name: "race".to_string(),
                protected: false,
                participants: Some(1),
                title: Some("OoT 64".to_string()),
            }]
        }
    );
    assert!(matches!(joined, ServerMessage::Snapshot { .. }));
}

#[tokio::test]
async fn an_older_protocol_is_refused() {
    let url = start_server().await;

    let (_, answer) = hello(&url, PROTOCOL_VERSION + 1).await;

    assert_eq!(
        answer,
        ServerMessage::Refused {
            reason: Refusal::VersionMismatch
        }
    );
}

#[tokio::test]
async fn a_wrong_password_can_be_retried_a_few_times() {
    let url = start_server().await;
    let (mut owner, _) = hello(&url, PROTOCOL_VERSION).await;
    send(&mut owner, join_message("race", Some("zelda"), "Link")).await;
    receive_skipping_participants(&mut owner).await;
    let (mut guest, _) = hello(&url, PROTOCOL_VERSION).await;

    let mut answers = Vec::new();
    for _ in 0..5 {
        send(&mut guest, join_message("race", Some("ganon"), "Ganon")).await;
        answers.push(receive(&mut guest).await);
    }

    let wrong = ServerMessage::Refused {
        reason: Refusal::WrongPassword,
    };
    assert_eq!(
        answers[..4],
        [wrong.clone(), wrong.clone(), wrong.clone(), wrong]
    );
    assert_eq!(
        answers[4],
        ServerMessage::Refused {
            reason: Refusal::TooManyAttempts
        }
    );
}

#[tokio::test]
async fn the_right_password_opens_the_room() {
    let url = start_server().await;
    let (mut owner, _) = hello(&url, PROTOCOL_VERSION).await;
    send(&mut owner, join_message("race", Some("zelda"), "Link")).await;
    receive_skipping_participants(&mut owner).await;
    let (mut guest, _) = hello(&url, PROTOCOL_VERSION).await;

    send(&mut guest, join_message("race", Some("zelda"), "Zelda")).await;

    assert!(matches!(
        receive_skipping_participants(&mut guest).await,
        ServerMessage::Snapshot { .. }
    ));
}
