//! One WebSocket: Hello, then Join, then changes both ways
//! (docs/06-architecture.md §6.2).

use crate::hub::{Hub, JoinRequest, Joined};
use axum::extract::ws::{Message, WebSocket};
use futures_util::{SinkExt, StreamExt};
use std::net::IpAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::broadcast::error::RecvError;
use tracker_protocol::PROTOCOL_VERSION;
use tracker_protocol::message::{ClientMessage, Refusal, ServerMessage};

/// Wrong passwords allowed on one connection before it closes.
const MAX_PASSWORD_ATTEMPTS: u32 = 5;
/// Messages allowed from one connection in `RATE_WINDOW`: a restored
/// session sends many at once, a flood keeps going.
const MAX_MESSAGES_PER_WINDOW: u32 = 600;
const RATE_WINDOW: Duration = Duration::from_secs(10);

/// Counts the messages of the current window.
struct RateLimit {
    window_started: Instant,
    count: u32,
}

impl RateLimit {
    fn new() -> RateLimit {
        RateLimit {
            window_started: Instant::now(),
            count: 0,
        }
    }

    /// Whether one more message is allowed now.
    fn allow(&mut self) -> bool {
        if self.window_started.elapsed() >= RATE_WINDOW {
            self.window_started = Instant::now();
            self.count = 0;
        }
        self.count += 1;
        self.count <= MAX_MESSAGES_PER_WINDOW
    }
}

async fn send(socket: &mut WebSocket, message: &ServerMessage) -> bool {
    socket
        .send(Message::Text(message.to_json().into()))
        .await
        .is_ok()
}

/// The next message of the client, or `None` when the socket closes.
async fn next_message(socket: &mut WebSocket) -> Option<Option<ClientMessage>> {
    loop {
        match socket.next().await? {
            Ok(Message::Text(text)) => return Some(ClientMessage::from_json(&text)),
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(Message::Binary(_) | Message::Ping(_) | Message::Pong(_)) => {}
        }
    }
}

pub async fn serve(mut socket: WebSocket, hub: Arc<Hub>, address: IpAddr) {
    let connection: u64 = hub.next_connection();
    match next_message(&mut socket).await {
        Some(Some(ClientMessage::Hello { protocol, .. })) if protocol == PROTOCOL_VERSION => {
            let welcome = ServerMessage::Welcome {
                connection,
                protocol: PROTOCOL_VERSION,
            };
            if !send(&mut socket, &welcome).await {
                return;
            }
        }
        Some(Some(ClientMessage::Hello { .. })) => {
            refuse(&mut socket, Refusal::VersionMismatch).await;
            return;
        }
        Some(Some(_) | None) => {
            refuse(&mut socket, Refusal::BadMessage).await;
            return;
        }
        None => return,
    }
    let Some(joined) = join(&mut socket, &hub, connection, address).await else {
        return;
    };
    let room_key: String = joined.room_key.clone();
    relay(socket, &hub, connection, joined).await;
    hub.leave(&room_key, connection);
}

async fn refuse(socket: &mut WebSocket, reason: Refusal) {
    send(socket, &ServerMessage::Refused { reason }).await;
}

/// Waits for a Join that succeeds; a few wrong passwords are allowed, and
/// the list of open rooms may be asked for before.
async fn join(
    socket: &mut WebSocket,
    hub: &Arc<Hub>,
    connection: u64,
    address: IpAddr,
) -> Option<Joined> {
    let mut wrong_passwords: u32 = 0;
    loop {
        let request: JoinRequest = match next_message(socket).await? {
            Some(ClientMessage::Join {
                room,
                password,
                name,
                initial,
                title,
                mode,
            }) => JoinRequest {
                room,
                password,
                name,
                initial,
                title,
                mode,
                connection,
                address,
            },
            Some(ClientMessage::ListRooms) => {
                let rooms = ServerMessage::Rooms { rooms: hub.list() };
                if !send(socket, &rooms).await {
                    return None;
                }
                continue;
            }
            Some(ClientMessage::Hello { .. } | ClientMessage::Change { .. }) | None => {
                refuse(socket, Refusal::BadMessage).await;
                return None;
            }
        };
        // Password hashing is slow on purpose: keep it off the async threads.
        let hub_for_join: Arc<Hub> = Arc::clone(hub);
        let joined = tokio::task::spawn_blocking(move || hub_for_join.join(request))
            .await
            .ok()?;
        match joined {
            Ok(joined) => {
                if !send(socket, &joined.snapshot).await {
                    return None;
                }
                return Some(joined);
            }
            Err(Refusal::WrongPassword) => {
                wrong_passwords += 1;
                if wrong_passwords >= MAX_PASSWORD_ATTEMPTS {
                    refuse(socket, Refusal::TooManyAttempts).await;
                    return None;
                }
                refuse(socket, Refusal::WrongPassword).await;
            }
            Err(
                reason @ (Refusal::VersionMismatch
                | Refusal::TooManyAttempts
                | Refusal::InvalidRoom
                | Refusal::ServerFull
                | Refusal::BadMessage
                | Refusal::TooFast
                | Refusal::RoomExists
                | Refusal::NoSuchRoom),
            ) => {
                refuse(socket, reason).await;
                return None;
            }
        }
    }
}

/// Changes of the client go to the room; messages of the room go to the client.
async fn relay(socket: WebSocket, hub: &Arc<Hub>, connection: u64, mut joined: Joined) {
    let (mut sender, mut receiver) = socket.split();
    let mut limit: RateLimit = RateLimit::new();
    loop {
        tokio::select! {
            incoming = receiver.next() => {
                let text = match incoming {
                    Some(Ok(Message::Text(text))) => text,
                    Some(Ok(Message::Binary(_) | Message::Ping(_) | Message::Pong(_))) => continue,
                    Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                };
                if !limit.allow() {
                    let refusal = ServerMessage::Refused { reason: Refusal::TooFast };
                    let _closing = sender.send(Message::Text(refusal.to_json().into())).await;
                    return;
                }
                match ClientMessage::from_json(&text) {
                    Some(ClientMessage::Change { change }) => {
                        hub.change(&joined.room_key, connection, change);
                    }
                    Some(ClientMessage::Hello { .. } | ClientMessage::Join { .. } | ClientMessage::ListRooms) | None => {
                        let refusal = ServerMessage::Refused { reason: Refusal::BadMessage };
                        let _closing = sender.send(Message::Text(refusal.to_json().into())).await;
                        return;
                    }
                }
            }
            outgoing = joined.receiver.recv() => {
                let message: ServerMessage = match outgoing {
                    Ok(message) => message,
                    // Too slow to follow: the client reconnects and gets a
                    // fresh snapshot.
                    Err(RecvError::Lagged(_) | RecvError::Closed) => return,
                };
                let closed: bool = message == ServerMessage::Closed;
                if sender.send(Message::Text(message.to_json().into())).await.is_err() || closed {
                    return;
                }
            }
        }
    }
}
