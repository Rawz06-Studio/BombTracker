//! The rooms, kept in memory only (docs/06-architecture.md §6.3).

use crate::password;
use std::collections::{BTreeMap, HashMap};
use std::net::IpAddr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::broadcast;
use tracker_protocol::message::{JoinMode, Refusal, RoomSummary, ServerMessage};
use tracker_protocol::state::{Change, RoomState};

/// The longest room name accepted.
const MAX_ROOM_NAME: usize = 64;
/// The longest composition title kept for the list of open rooms.
const MAX_TITLE: usize = 80;
/// The longest participant name accepted.
const MAX_PARTICIPANT_NAME: usize = 32;
/// Messages waiting for a slow participant before it misses some.
const BROADCAST_CAPACITY: usize = 256;
/// Wrong passwords allowed from one address in `FAILURE_WINDOW`.
const MAX_FAILURES_PER_ADDRESS: u32 = 20;
/// How long wrong passwords of an address are remembered.
const FAILURE_WINDOW: Duration = Duration::from_secs(10 * 60);

/// A room and the people in it.
struct Room {
    /// The name as its creator wrote it.
    name: String,
    /// The title of the composition, given by the creator's client.
    title: String,
    state: RoomState,
    revision: u64,
    password_hash: Option<String>,
    participants: BTreeMap<u64, String>,
    sender: broadcast::Sender<ServerMessage>,
    last_activity: Instant,
}

impl Room {
    fn participant_names(&self) -> Vec<String> {
        self.participants.values().cloned().collect()
    }
}

/// What joining a room gives.
pub struct Joined {
    pub room_key: String,
    pub snapshot: ServerMessage,
    pub receiver: broadcast::Receiver<ServerMessage>,
}

/// What a participant asks to join.
pub struct JoinRequest {
    pub room: String,
    pub password: Option<String>,
    pub name: String,
    pub initial: RoomState,
    /// The title of the composition, kept if this request creates the room.
    pub title: String,
    pub mode: JoinMode,
    pub connection: u64,
    /// Where the participant connects from, to limit password guessing.
    pub address: IpAddr,
}

/// Wrong passwords of one address since `since`.
struct Failures {
    count: u32,
    since: Instant,
}

/// Every room of the server.
pub struct Hub {
    rooms: Mutex<HashMap<String, Room>>,
    failures: Mutex<HashMap<IpAddr, Failures>>,
    next_connection: AtomicU64,
    max_rooms: usize,
}

/// Room names are compared without case: "Zelda-Cup" is "zelda-cup".
fn room_key(name: &str) -> String {
    name.trim().to_lowercase()
}

impl Hub {
    pub fn new(max_rooms: usize) -> Hub {
        Hub {
            rooms: Mutex::new(HashMap::new()),
            failures: Mutex::new(HashMap::new()),
            next_connection: AtomicU64::new(1),
            max_rooms,
        }
    }

    pub fn next_connection(&self) -> u64 {
        self.next_connection.fetch_add(1, Ordering::Relaxed)
    }

    /// Joins `request.room`, creating it with the request's state and
    /// password if it does not exist.
    pub fn join(&self, request: JoinRequest) -> Result<Joined, Refusal> {
        let key: String = room_key(&request.room);
        if key.is_empty() || key.chars().count() > MAX_ROOM_NAME {
            return Err(Refusal::InvalidRoom);
        }
        let name: String = request
            .name
            .trim()
            .chars()
            .take(MAX_PARTICIPANT_NAME)
            .collect();
        let mut rooms = self.rooms.lock().map_err(|_| Refusal::BadMessage)?;
        let exists: bool = rooms.contains_key(&key);
        match (request.mode, exists) {
            (JoinMode::Create, true) => return Err(Refusal::RoomExists),
            (JoinMode::Join, false) => return Err(Refusal::NoSuchRoom),
            (JoinMode::Create, false)
            | (JoinMode::Join, true)
            | (JoinMode::JoinOrCreate, true | false) => {}
        }
        if let Some(room) = rooms.get_mut(&key) {
            if let Some(expected) = &room.password_hash {
                if self.blocked(request.address) {
                    return Err(Refusal::TooManyAttempts);
                }
                let given: &str = request.password.as_deref().unwrap_or("");
                if !password::verify(given, expected) {
                    self.record_failure(request.address);
                    return Err(Refusal::WrongPassword);
                }
            }
            return Ok(enter(room, key, request.connection, name));
        }
        if rooms.len() >= self.max_rooms {
            return Err(Refusal::ServerFull);
        }
        let password_hash: Option<String> = match request.password.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(written) => Some(password::hash(written).ok_or(Refusal::BadMessage)?),
        };
        let (sender, _) = broadcast::channel(BROADCAST_CAPACITY);
        let room: &mut Room = rooms.entry(key.clone()).or_insert(Room {
            name: request.room.trim().to_string(),
            title: request.title.trim().chars().take(MAX_TITLE).collect(),
            state: request.initial,
            revision: 0,
            password_hash,
            participants: BTreeMap::new(),
            sender,
            last_activity: Instant::now(),
        });
        Ok(enter(room, key, request.connection, name))
    }

    /// Whether `address` guessed wrong too often lately.
    fn blocked(&self, address: IpAddr) -> bool {
        let Ok(failures) = self.failures.lock() else {
            return true;
        };
        failures.get(&address).is_some_and(|failures| {
            failures.since.elapsed() < FAILURE_WINDOW && failures.count >= MAX_FAILURES_PER_ADDRESS
        })
    }

    fn record_failure(&self, address: IpAddr) {
        let Ok(mut failures) = self.failures.lock() else {
            return;
        };
        let entry: &mut Failures = failures.entry(address).or_insert(Failures {
            count: 0,
            since: Instant::now(),
        });
        if entry.since.elapsed() >= FAILURE_WINDOW {
            entry.count = 0;
            entry.since = Instant::now();
        }
        entry.count += 1;
    }

    /// Applies a change of a participant and sends it to everyone.
    pub fn change(&self, room_key: &str, connection: u64, change: Change) {
        let Ok(mut rooms) = self.rooms.lock() else {
            return;
        };
        let Some(room) = rooms.get_mut(room_key) else {
            return;
        };
        room.state.apply(&change);
        room.revision += 1;
        room.last_activity = Instant::now();
        // No receiver only means nobody else listens right now.
        let _nobody = room.sender.send(ServerMessage::Update {
            change,
            revision: room.revision,
            origin: connection,
        });
    }

    /// A participant left; the others see the new list.
    pub fn leave(&self, room_key: &str, connection: u64) {
        let Ok(mut rooms) = self.rooms.lock() else {
            return;
        };
        if let Some(room) = rooms.get_mut(room_key) {
            room.participants.remove(&connection);
            let _nobody = room.sender.send(ServerMessage::Participants {
                names: room.participant_names(),
            });
        }
    }

    /// Deletes the rooms without activity for `timeout`, telling the people
    /// still in them. Returns how many were deleted.
    pub fn remove_idle(&self, timeout: Duration) -> usize {
        let Ok(mut rooms) = self.rooms.lock() else {
            return 0;
        };
        let before: usize = rooms.len();
        rooms.retain(|_, room| {
            let keep: bool = room.last_activity.elapsed() < timeout;
            if !keep {
                let _nobody = room.sender.send(ServerMessage::Closed);
            }
            keep
        });
        let removed: usize = before - rooms.len();
        if let Ok(mut failures) = self.failures.lock() {
            failures.retain(|_, failures| failures.since.elapsed() < FAILURE_WINDOW);
        }
        removed
    }

    /// The open rooms, sorted by name. A room with a password hides who is
    /// in it and what it tracks (docs/06-architecture.md §6.3).
    pub fn list(&self) -> Vec<RoomSummary> {
        let Ok(rooms) = self.rooms.lock() else {
            return Vec::new();
        };
        let mut summaries: Vec<RoomSummary> = rooms.values().map(summary).collect();
        summaries.sort_by_key(|summary| summary.name.to_lowercase());
        summaries
    }

    pub fn room_count(&self) -> usize {
        self.rooms.lock().map_or(0, |rooms| rooms.len())
    }
}

fn summary(room: &Room) -> RoomSummary {
    let protected: bool = room.password_hash.is_some();
    if protected {
        return RoomSummary {
            name: room.name.clone(),
            protected,
            participants: None,
            title: None,
        };
    }
    let title: Option<String> = if room.title.is_empty() {
        None
    } else {
        Some(room.title.clone())
    };
    RoomSummary {
        name: room.name.clone(),
        protected,
        participants: Some(u32::try_from(room.participants.len()).unwrap_or(u32::MAX)),
        title,
    }
}

fn enter(room: &mut Room, key: String, connection: u64, name: String) -> Joined {
    room.participants.insert(connection, name);
    room.last_activity = Instant::now();
    let receiver: broadcast::Receiver<ServerMessage> = room.sender.subscribe();
    let names: Vec<String> = room.participant_names();
    let _nobody = room.sender.send(ServerMessage::Participants {
        names: names.clone(),
    });
    Joined {
        room_key: key,
        snapshot: ServerMessage::Snapshot {
            room: room.name.clone(),
            state: room.state.clone(),
            revision: room.revision,
            participants: names,
        },
        receiver,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracker_protocol::state::ItemData;

    fn request(room: &str, password: Option<&str>, connection: u64) -> JoinRequest {
        JoinRequest {
            room: room.to_string(),
            password: password.map(str::to_string),
            name: format!("player {connection}"),
            initial: RoomState::empty(),
            title: format!("title of {room}"),
            mode: JoinMode::JoinOrCreate,
            connection,
            address: IpAddr::from([127, 0, 0, 1]),
        }
    }

    #[test]
    fn room_names_ignore_case() {
        let hub = Hub::new(10);

        let first = hub.join(request("Zelda-Cup", None, 1)).ok().unwrap();
        let second = hub.join(request("zelda-cup", None, 2)).ok().unwrap();

        assert_eq!(first.room_key, second.room_key);
        assert_eq!(hub.room_count(), 1);
    }

    #[test]
    fn a_room_with_a_password_refuses_a_wrong_one() {
        let hub = Hub::new(10);
        hub.join(request("race", Some("zelda"), 1)).ok().unwrap();

        let wrong = hub.join(request("race", Some("ganon"), 2));
        let right = hub.join(request("race", Some("zelda"), 3));

        assert_eq!(wrong.err(), Some(Refusal::WrongPassword));
        assert!(right.is_ok());
    }

    #[test]
    fn an_address_guessing_too_often_is_blocked() {
        let hub = Hub::new(10);
        hub.join(request("race", Some("zelda"), 1)).ok().unwrap();

        for _ in 0..MAX_FAILURES_PER_ADDRESS {
            hub.join(request("race", Some("ganon"), 2)).err().unwrap();
        }
        let right = hub.join(request("race", Some("zelda"), 3));

        assert_eq!(right.err(), Some(Refusal::TooManyAttempts));
    }

    #[test]
    fn changes_go_into_the_room_state() {
        let hub = Hub::new(10);
        hub.join(request("race", None, 1)).ok().unwrap();

        hub.change(
            "race",
            1,
            Change::Item {
                item: "oot/bow".to_string(),
                state: Some(ItemData {
                    progress: 1,
                    marks: Vec::new(),
                }),
            },
        );
        let joined = hub.join(request("race", None, 2)).ok().unwrap();

        let ServerMessage::Snapshot {
            state, revision, ..
        } = joined.snapshot
        else {
            panic!("joining gives a snapshot");
        };
        assert_eq!(revision, 1);
        assert!(state.items.contains_key("oot/bow"));
    }

    #[test]
    fn the_server_refuses_rooms_beyond_its_limit() {
        let hub = Hub::new(1);
        hub.join(request("one", None, 1)).ok().unwrap();

        assert_eq!(
            hub.join(request("two", None, 2)).err(),
            Some(Refusal::ServerFull)
        );
    }

    #[test]
    fn idle_rooms_are_deleted() {
        let hub = Hub::new(10);
        let mut joined = hub.join(request("race", None, 1)).ok().unwrap();

        let removed = hub.remove_idle(Duration::ZERO);

        assert_eq!(removed, 1);
        assert_eq!(hub.room_count(), 0);
        let mut closed = false;
        while let Ok(message) = joined.receiver.try_recv() {
            closed = closed || message == ServerMessage::Closed;
        }
        assert!(closed);
    }

    #[test]
    fn create_needs_a_free_name_and_join_an_open_room() {
        let hub = Hub::new(10);
        let mut create = request("race", None, 1);
        create.mode = JoinMode::Create;
        let mut join_missing = request("other", None, 2);
        join_missing.mode = JoinMode::Join;
        let mut create_again = request("Race", None, 3);
        create_again.mode = JoinMode::Create;
        let mut join = request("race", None, 4);
        join.mode = JoinMode::Join;

        assert!(hub.join(create).is_ok());
        assert_eq!(hub.join(join_missing).err(), Some(Refusal::NoSuchRoom));
        assert_eq!(hub.join(create_again).err(), Some(Refusal::RoomExists));
        assert!(hub.join(join).is_ok());
        assert_eq!(hub.room_count(), 1);
    }

    #[test]
    fn the_list_hides_what_a_password_protects() {
        let hub = Hub::new(10);
        hub.join(request("Zelda", None, 1)).ok().unwrap();
        hub.join(request("zelda", None, 2)).ok().unwrap();
        hub.join(request("ganon", Some("secret"), 3)).ok().unwrap();

        let rooms = hub.list();

        assert_eq!(
            rooms,
            vec![
                RoomSummary {
                    name: "ganon".to_string(),
                    protected: true,
                    participants: None,
                    title: None,
                },
                RoomSummary {
                    name: "Zelda".to_string(),
                    protected: false,
                    participants: Some(2),
                    title: Some("title of Zelda".to_string()),
                },
            ]
        );
    }

    #[test]
    fn empty_and_long_room_names_are_refused() {
        let hub = Hub::new(10);

        assert_eq!(
            hub.join(request("  ", None, 1)).err(),
            Some(Refusal::InvalidRoom)
        );
        assert_eq!(
            hub.join(request(&"x".repeat(65), None, 1)).err(),
            Some(Refusal::InvalidRoom)
        );
    }
}
