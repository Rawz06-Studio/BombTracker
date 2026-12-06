//! The room joined by this tracker (docs/06-architecture.md §6).
//!
//! The host only carries the socket: it gives the received texts to the
//! engine and sends the texts of its outbox. Every rule of the protocol stays
//! here, in Rust.
//!
//! After each local input, the session is compared with what the room knows
//! and the differences are sent. Changes not confirmed yet are kept: after a
//! reconnection they are applied again on top of the room's snapshot and sent
//! again.

use crate::dto::{ArrangementSave, HintSave, ItemSave, NoteSave, PartSave, SessionSave};
use crate::hints::{HintParts, hint_from_parts};
use crate::save;
use tracker_application::recent::session_title;
use tracker_application::session::Session;
use tracker_domain::composition::Composition;
use tracker_domain::hint::{Hint, HintSlot};
use tracker_domain::id::{Identifier, ItemId};
use tracker_domain::item::ItemState;
use tracker_domain::tracker::Command;
use tracker_protocol::PROTOCOL_VERSION;
use tracker_protocol::client::{SyncClient, UpdateOutcome};
use tracker_protocol::message::{ClientMessage, JoinMode, Refusal, RoomSummary, ServerMessage};
use tracker_protocol::state::{
    ArrangementData, Change, CompositionData, HintData, ItemData, RoomState, hint_key, hint_slot,
};

/// The messages that ask the server for its open rooms, on a socket that
/// joins nothing.
pub fn room_list_request(tracker_version: &str) -> Vec<String> {
    let hello: ClientMessage = ClientMessage::Hello {
        protocol: PROTOCOL_VERSION,
        tracker: tracker_version.to_string(),
    };
    vec![hello.to_json(), ClientMessage::ListRooms.to_json()]
}

/// The open rooms, if `text` is the server's list.
pub fn read_room_list(text: &str) -> Option<Vec<RoomSummary>> {
    match ServerMessage::from_json(text)? {
        ServerMessage::Rooms { rooms } => Some(rooms),
        ServerMessage::Welcome { .. }
        | ServerMessage::Refused { .. }
        | ServerMessage::Snapshot { .. }
        | ServerMessage::Update { .. }
        | ServerMessage::Participants { .. }
        | ServerMessage::Closed => None,
    }
}

/// Where the room stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomStatus {
    /// Joining for the first time.
    Connecting,
    Connected,
    /// The socket dropped; changes go on locally.
    Reconnecting,
    /// The server said no; the room is not joined.
    Refused(Refusal),
    /// The server deleted the room.
    Closed,
}

/// The room joined, or being joined.
pub struct Room {
    name: String,
    password: Option<String>,
    player: String,
    tracker_version: String,
    /// What the first Join expects; a Join after a drop always accepts to
    /// create the room again, in case the server lost it.
    mode: JoinMode,
    status: RoomStatus,
    participants: Vec<String>,
    client: SyncClient,
    /// The state of the session as last sent or received.
    shared: RoomState,
    /// Whether a snapshot was ever received: before it, the local session is
    /// about to be replaced and nothing is sent.
    joined: bool,
    /// Our changes the server has not sent back yet, oldest first.
    unconfirmed: Vec<Change>,
    outbox: Vec<String>,
}

impl Room {
    pub fn new(
        name: String,
        password: Option<String>,
        player: String,
        tracker_version: String,
        mode: JoinMode,
    ) -> Room {
        Room {
            name,
            password,
            player,
            tracker_version,
            mode,
            status: RoomStatus::Connecting,
            participants: Vec::new(),
            client: SyncClient::new(),
            shared: RoomState::empty(),
            joined: false,
            unconfirmed: Vec::new(),
            outbox: Vec::new(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn status(&self) -> RoomStatus {
        self.status
    }

    pub fn participants(&self) -> &[String] {
        &self.participants
    }

    /// The messages to send now; the outbox is emptied.
    pub fn take_outbox(&mut self) -> Vec<String> {
        std::mem::take(&mut self.outbox)
    }

    /// The socket is open: say hello.
    pub fn opened(&mut self) {
        self.send(ClientMessage::Hello {
            protocol: PROTOCOL_VERSION,
            tracker: self.tracker_version.clone(),
        });
    }

    /// The socket dropped. Unless the server refused or closed the room, the
    /// host opens a new one.
    pub fn closed(&mut self) {
        self.client.disconnected();
        match self.status {
            RoomStatus::Connecting | RoomStatus::Connected | RoomStatus::Reconnecting => {
                if self.joined {
                    self.status = RoomStatus::Reconnecting;
                }
            }
            RoomStatus::Refused(_) | RoomStatus::Closed => {}
        }
    }

    /// Sends what changed in `session` since the last sync.
    pub fn sync(&mut self, session: &Session) {
        if !self.joined {
            return;
        }
        let now: RoomState = room_state(session);
        let changes: Vec<Change> = self.shared.changes_to(&now);
        self.shared = now;
        for change in changes {
            if self.status == RoomStatus::Connected {
                self.send_change(change.clone());
            }
            self.unconfirmed.push(change);
        }
    }

    /// Handles a message of the server; `session` is the session to update.
    pub fn receive(&mut self, text: &str, session: &mut Session) {
        let Some(message) = ServerMessage::from_json(text) else {
            return;
        };
        match message {
            ServerMessage::Welcome { connection, .. } => {
                self.client.welcomed(connection);
                self.send(ClientMessage::Join {
                    room: self.name.clone(),
                    password: self.password.clone(),
                    name: self.player.clone(),
                    initial: room_state(session),
                    title: session_title(session.library(), session.composition()),
                    mode: if self.joined {
                        JoinMode::JoinOrCreate
                    } else {
                        self.mode
                    },
                });
            }
            ServerMessage::Refused { reason } => self.status = RoomStatus::Refused(reason),
            ServerMessage::Snapshot {
                room,
                state,
                revision,
                participants,
            } => self.snapshot(session, room, state, revision, participants),
            ServerMessage::Update {
                change,
                revision,
                origin,
            } => self.update(session, change, revision, origin),
            ServerMessage::Participants { names } => self.participants = names,
            ServerMessage::Closed => self.status = RoomStatus::Closed,
            // Only the home screen asks for the list, on a socket of its own.
            ServerMessage::Rooms { .. } => {}
        }
    }

    fn snapshot(
        &mut self,
        session: &mut Session,
        room: String,
        state: RoomState,
        revision: u64,
        participants: Vec<String>,
    ) {
        self.name = room;
        self.participants = participants;
        self.client.snapshot(revision);
        replace_session(session, &state);
        // Changes made while away go on top of the room's state, again.
        let pending: Vec<Change> = std::mem::take(&mut self.unconfirmed);
        for change in &pending {
            apply_change(session, change);
        }
        self.shared = room_state(session);
        self.joined = true;
        self.status = RoomStatus::Connected;
        for change in pending {
            self.send_change(change.clone());
            self.unconfirmed.push(change);
        }
    }

    fn update(&mut self, session: &mut Session, change: Change, revision: u64, origin: u64) {
        if self.client.connection() == Some(origin) && !self.unconfirmed.is_empty() {
            // The server sends our changes back in the order we sent them.
            self.unconfirmed.remove(0);
        }
        match self.client.update(&change, revision, origin) {
            UpdateOutcome::Apply => {
                apply_change(session, &change);
                self.shared = room_state(session);
            }
            UpdateOutcome::Skip => {}
        }
    }

    fn send_change(&mut self, change: Change) {
        self.client.sent(&change);
        self.send(ClientMessage::Change { change });
    }

    fn send(&mut self, message: ClientMessage) {
        self.outbox.push(message.to_json());
    }
}

/// The session as the room shares it.
pub fn room_state(session: &Session) -> RoomState {
    let saved: SessionSave = save::save(session);
    RoomState {
        composition: CompositionData {
            arrangement: saved.arrangement.as_ref().map(arrangement_data),
            hidden: saved.hidden,
        },
        items: saved
            .items
            .into_iter()
            .map(|item| {
                let data: ItemData = ItemData {
                    progress: item.progress,
                    marks: item.marks,
                };
                (item.item, data)
            })
            .collect(),
        notes: saved
            .notes
            .into_iter()
            .map(|note| (note.note, note.text))
            .collect(),
        hints: saved
            .hints
            .into_iter()
            .map(|hint| {
                let key: String = hint_key(&hint.list, hint.index);
                let data: HintData = HintData {
                    game: hint.game,
                    kind: hint.kind,
                    values: hint.values,
                    note: hint.note,
                    done: hint.done,
                };
                (key, data)
            })
            .collect(),
    }
}

fn arrangement_data(saved: &ArrangementSave) -> ArrangementData {
    match saved {
        ArrangementSave::Pane { layout } => ArrangementData::Pane {
            layout: layout.clone(),
        },
        ArrangementSave::Split { row, parts } => ArrangementData::Split {
            row: *row,
            parts: parts
                .iter()
                .map(|part| arrangement_data(&part.arrangement))
                .collect(),
        },
    }
}

fn arrangement_save(data: &ArrangementData) -> ArrangementSave {
    match data {
        ArrangementData::Pane { layout } => ArrangementSave::Pane {
            layout: layout.clone(),
        },
        ArrangementData::Split { row, parts } => ArrangementSave::Split {
            row: *row,
            parts: parts
                .iter()
                .map(|part| PartSave {
                    arrangement: arrangement_save(part),
                })
                .collect(),
        },
    }
}

/// A room state in the saved form, to reuse the reading of saves.
fn as_save(state: &RoomState) -> SessionSave {
    SessionSave {
        version: save::SAVE_VERSION,
        // The zoom is each player's own: a room does not carry it.
        zoom: None,
        arrangement: state.composition.arrangement.as_ref().map(arrangement_save),
        hidden: state.composition.hidden.clone(),
        items: state
            .items
            .iter()
            .map(|(item, data)| ItemSave {
                item: item.clone(),
                progress: data.progress,
                marks: data.marks.clone(),
            })
            .collect(),
        notes: state
            .notes
            .iter()
            .map(|(note, text)| NoteSave {
                note: note.clone(),
                text: text.clone(),
            })
            .collect(),
        hints: state
            .hints
            .iter()
            .filter_map(|(key, data)| {
                let (list, index) = hint_slot(key)?;
                Some(HintSave {
                    list: list.to_string(),
                    index,
                    game: data.game.clone(),
                    kind: data.kind.clone(),
                    values: data.values.clone(),
                    note: data.note.clone(),
                    done: data.done,
                })
            })
            .collect(),
    }
}

/// The session takes the state of the room. A room without layouts keeps the
/// layouts on screen: they are sent to the room right after.
fn replace_session(session: &mut Session, state: &RoomState) {
    let saved: SessionSave = as_save(state);
    let composition: Option<Composition> = save::composition(&saved);
    let states: save::SavedStates = save::states(&saved, session.tracker());
    session.replace_with(composition, states.items, states.notes, states.hints);
}

/// Applies a change of the room to the session, without history. What the
/// loaded packs do not know is skipped.
fn apply_change(session: &mut Session, change: &Change) {
    match change {
        Change::Item { item, state } => {
            let Ok(id) = ItemId::parse(item) else {
                return;
            };
            let next: ItemState = match state {
                Some(data) => ItemState {
                    progress: data.progress,
                    marks: data.marks.clone(),
                },
                None => match session.tracker().definition(&id) {
                    Some(definition) => definition.initial_state(),
                    None => return,
                },
            };
            session.apply_remote(Command::SetItem(id, next));
        }
        Change::Note { note, text } => {
            if let Ok(note) = Identifier::parse(note) {
                session.apply_remote(Command::SetNote {
                    note,
                    text: text.clone(),
                });
            }
        }
        Change::Hint { list, index, hint } => {
            let Ok(list) = Identifier::parse(list) else {
                return;
            };
            let slot: HintSlot = HintSlot {
                list,
                index: *index,
            };
            let written: Option<Hint> = match hint {
                Some(data) => hint_from_parts(
                    session.tracker(),
                    HintParts {
                        game: data.game.clone(),
                        kind: data.kind.clone(),
                        values: data.values.clone(),
                        note: data.note.clone(),
                        done: data.done,
                    },
                ),
                None => blank_hint(session, &slot),
            };
            if let Some(remote) = written {
                session.apply_remote(Command::SetHint { slot, hint: remote });
            }
        }
        Change::Composition { composition } => {
            let saved: SessionSave = as_save(&RoomState {
                composition: composition.clone(),
                ..RoomState::empty()
            });
            let next: Composition = save::composition(&saved).unwrap_or_else(Composition::empty);
            session.use_remote_composition(next);
        }
        Change::Reset => session.apply_remote(Command::Reset),
    }
}

/// The hint in `slot`, emptied: writing it removes the line.
fn blank_hint(session: &Session, slot: &HintSlot) -> Option<Hint> {
    let current: &Hint = session.tracker().hint(slot)?;
    Some(Hint {
        game: current.game.clone(),
        kind: current.kind.clone(),
        values: vec![None; current.values.len()],
        note: String::new(),
        done: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library_of;
    use std::path::Path;
    use tracker_domain::layout::Action;
    use tracker_pack::disk::read_folder;
    use tracker_pack::pack::read_pack;

    fn session() -> Session {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/oot");
        let pack = read_pack(&read_folder(&folder).unwrap()).pack.unwrap();
        let mut composition = Composition::empty();
        composition.add(pack.layouts[0].id.clone());
        Session::open(library_of(&[pack]).unwrap(), composition).unwrap()
    }

    fn bow() -> ItemId {
        ItemId::parse("oot/bow").unwrap()
    }

    /// A server with one room, answering one message at a time.
    struct FakeServer {
        state: RoomState,
        revision: u64,
    }

    impl FakeServer {
        fn new(state: RoomState) -> FakeServer {
            FakeServer { state, revision: 0 }
        }

        /// The answers to the messages of `room`'s outbox, from `connection`.
        fn answer(&mut self, room: &mut Room, connection: u64) -> Vec<String> {
            let mut answers = Vec::new();
            for text in room.take_outbox() {
                let message = match ClientMessage::from_json(&text).unwrap() {
                    ClientMessage::Hello { .. } => ServerMessage::Welcome {
                        connection,
                        protocol: PROTOCOL_VERSION,
                    },
                    ClientMessage::Join { .. } => ServerMessage::Snapshot {
                        room: "race".to_string(),
                        state: self.state.clone(),
                        revision: self.revision,
                        participants: vec!["Link".to_string()],
                    },
                    ClientMessage::ListRooms => ServerMessage::Rooms { rooms: Vec::new() },
                    ClientMessage::Change { change } => {
                        self.state.apply(&change);
                        self.revision += 1;
                        ServerMessage::Update {
                            change,
                            revision: self.revision,
                            origin: connection,
                        }
                    }
                };
                answers.push(message.to_json());
            }
            answers
        }
    }

    /// Opens the socket and plays every exchange until nothing is left.
    fn play(room: &mut Room, session: &mut Session, server: &mut FakeServer, connection: u64) {
        loop {
            let answers = server.answer(room, connection);
            if answers.is_empty() {
                return;
            }
            for answer in answers {
                room.receive(&answer, session);
            }
        }
    }

    #[test]
    fn the_room_list_is_asked_after_hello_and_read_back() {
        let request = room_list_request("1.0.0");
        let answer = ServerMessage::Rooms {
            rooms: vec![RoomSummary {
                name: "race".to_string(),
                protected: false,
                participants: Some(2),
                title: Some("OoT 64".to_string()),
            }],
        };

        assert_eq!(request.len(), 2);
        assert!(matches!(
            ClientMessage::from_json(&request[0]),
            Some(ClientMessage::Hello { .. })
        ));
        assert_eq!(
            ClientMessage::from_json(&request[1]),
            Some(ClientMessage::ListRooms)
        );
        assert_eq!(read_room_list(&answer.to_json()).unwrap().len(), 1);
        assert_eq!(read_room_list(&ServerMessage::Closed.to_json()), None);
    }

    fn new_room() -> Room {
        Room::new(
            "race".to_string(),
            None,
            "Link".to_string(),
            "test".to_string(),
            JoinMode::JoinOrCreate,
        )
    }

    fn state_with_bow() -> RoomState {
        let mut state = RoomState::empty();
        state.apply(&Change::Item {
            item: "oot/bow".to_string(),
            state: Some(ItemData {
                progress: 1,
                marks: Vec::new(),
            }),
        });
        state
    }

    #[test]
    fn joining_takes_the_state_of_the_room() {
        let mut session = session();
        let mut room = new_room();
        let mut server = FakeServer::new(state_with_bow());

        room.opened();
        play(&mut room, &mut session, &mut server, 1);

        assert_eq!(room.status(), RoomStatus::Connected);
        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
    }

    #[test]
    fn a_local_change_reaches_the_room() {
        let mut session = session();
        let mut room = new_room();
        let mut server = FakeServer::new(RoomState::empty());
        room.opened();
        play(&mut room, &mut session, &mut server, 1);

        session.act(bow(), Action::Advance).unwrap();
        room.sync(&session);
        play(&mut room, &mut session, &mut server, 1);

        assert!(server.state.items.contains_key("oot/bow"));
        assert!(room.unconfirmed.is_empty());
    }

    #[test]
    fn a_change_of_someone_else_shows_here() {
        let mut session = session();
        let mut room = new_room();
        let mut server = FakeServer::new(RoomState::empty());
        room.opened();
        play(&mut room, &mut session, &mut server, 1);
        let update = ServerMessage::Update {
            change: RoomState::empty().changes_to(&state_with_bow())[0].clone(),
            revision: 1,
            origin: 2,
        };

        room.receive(&update.to_json(), &mut session);

        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
        assert!(room.take_outbox().is_empty());
        assert!(!session.can_undo());
    }

    #[test]
    fn changes_made_while_away_are_sent_after_reconnecting() {
        let mut session = session();
        let mut room = new_room();
        let mut server = FakeServer::new(RoomState::empty());
        room.opened();
        play(&mut room, &mut session, &mut server, 1);

        room.closed();
        session.act(bow(), Action::Advance).unwrap();
        room.sync(&session);
        let status_while_away = room.status();
        let sent_while_away = room.take_outbox();
        room.opened();
        play(&mut room, &mut session, &mut server, 2);

        assert_eq!(status_while_away, RoomStatus::Reconnecting);
        assert!(sent_while_away.is_empty());
        assert_eq!(room.status(), RoomStatus::Connected);
        assert!(server.state.items.contains_key("oot/bow"));
        assert_eq!(session.tracker().state(&bow()), Some(ItemState::at(1)));
    }

    #[test]
    fn a_wrong_password_is_reported() {
        let mut session = session();
        let mut room = new_room();
        let refused = ServerMessage::Refused {
            reason: Refusal::WrongPassword,
        };

        room.receive(&refused.to_json(), &mut session);
        room.closed();

        assert_eq!(room.status(), RoomStatus::Refused(Refusal::WrongPassword));
    }
}
