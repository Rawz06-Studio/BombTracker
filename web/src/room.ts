// The socket of a room (docs/06-architecture.md §6, port SyncTransport). It
// only carries texts: the engine writes and reads every message, and decides
// what the room's state is.
import type { Engine, OpenRoomView } from "./engine/tracker_wasm.js";
import { roomPath } from "./navigation.js";
import type { JoinRequest } from "./renderer/room-dialog.js";

/** How long the home screen waits for the list of open rooms. */
const ROOM_LIST_TIMEOUT_MS = 5000;

/** Waits between reconnection attempts, in milliseconds. */
const RETRY_DELAYS_MS = [1000, 2000, 4000, 8000, 15000];

/** Where rooms are served: the server of the settings, else the build's
 * one. The web version is served by the room server itself; the desktop app
 * and the dev server use a local server until an official address exists. */
export function roomServerUrl(setting: string | null | undefined): string {
  if (setting) {
    return setting;
  }
  const configured = import.meta.env.VITE_ROOM_SERVER as string | undefined;
  if (configured) {
    return configured;
  }
  const { protocol, host } = window.location;
  if (protocol === "http:" || protocol === "https:") {
    return `${protocol === "https:" ? "wss:" : "ws:"}//${host}/ws`;
  }
  return "ws://localhost:3000/ws";
}

/** The link of a room, without its password (docs/06-architecture.md §6.3). */
export function roomLink(room: string, server: string): string {
  const address = new URL(server);
  const origin = `${address.protocol === "wss:" ? "https:" : "http:"}//${address.host}`;
  return `${origin}${roomPath(room)}`;
}

export interface RoomConnection {
  /** Sends what the engine has to send. */
  flush(): void;
  /** Leaves the room and closes the socket. */
  leave(): void;
}

/** Joins a room and keeps the socket open, reconnecting while the engine
 * says the room is still joined. `changed` runs after every message. */
export function connectRoom(
  engine: Engine,
  join: JoinRequest,
  server: string,
  changed: () => void,
): RoomConnection {
  engine.joinRoom(join.room, join.password, join.name, join.mode);
  let socket: WebSocket | null = null;
  let attempts = 0;
  let retryTimer: number | undefined;
  let left = false;

  const flush = (): void => {
    const messages = engine.roomOutbox();
    if (socket?.readyState !== WebSocket.OPEN) {
      return;
    }
    for (const message of messages) {
      socket.send(message);
    }
  };

  const open = (): void => {
    const opened = new WebSocket(server);
    socket = opened;
    opened.addEventListener("open", () => {
      attempts = 0;
      engine.roomOpened();
      flush();
    });
    opened.addEventListener("message", (event: MessageEvent) => {
      if (typeof event.data === "string") {
        engine.roomReceive(event.data);
        flush();
        changed();
      }
    });
    opened.addEventListener("close", () => {
      if (left || socket !== opened) {
        return;
      }
      engine.roomClosed();
      changed();
      const status = engine.roomStatus().room?.status;
      if (status === "connecting" || status === "reconnecting") {
        const delay = RETRY_DELAYS_MS[Math.min(attempts, RETRY_DELAYS_MS.length - 1)];
        attempts += 1;
        retryTimer = window.setTimeout(open, delay);
      }
    });
  };

  open();
  return {
    flush,
    leave(): void {
      left = true;
      window.clearTimeout(retryTimer);
      socket?.close();
      engine.leaveRoom();
      changed();
    },
  };
}

/** The open rooms of `server`, on a socket of its own that joins nothing
 * (docs/06-architecture.md §6.3). Rejects when the server cannot be reached
 * or does not answer in time. */
export function fetchOpenRooms(engine: Engine, server: string): Promise<OpenRoomView[]> {
  return new Promise((resolve, reject) => {
    let socket: WebSocket;
    try {
      socket = new WebSocket(server);
    } catch (error: unknown) {
      reject(error);
      return;
    }
    let settled = false;
    const finish = (rooms: OpenRoomView[] | null, error?: unknown): void => {
      if (settled) {
        return;
      }
      settled = true;
      window.clearTimeout(timer);
      socket.close();
      if (rooms === null) {
        reject(error ?? new Error("The room server did not answer."));
      } else {
        resolve(rooms);
      }
    };
    const timer = window.setTimeout(() => finish(null), ROOM_LIST_TIMEOUT_MS);
    socket.addEventListener("open", () => {
      for (const message of engine.roomListRequest()) {
        socket.send(message);
      }
    });
    socket.addEventListener("message", (event: MessageEvent) => {
      if (typeof event.data !== "string") {
        return;
      }
      const rooms = engine.readRoomList(event.data).rooms;
      if (rooms !== undefined && rooms !== null) {
        finish(rooms);
      }
    });
    socket.addEventListener("error", () =>
      finish(null, new Error("The room server cannot be reached.")),
    );
    socket.addEventListener("close", () =>
      finish(null, new Error("The room server closed the connection.")),
    );
  });
}
