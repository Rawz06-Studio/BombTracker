// The "Join room" dialog (docs/07-interface.md §3.6).
import type { RefusalName } from "../engine/tracker_wasm.js";

export interface JoinRequest {
  room: string;
  password: string;
  name: string;
}

/** What a refusal of the server means for the player. */
export function refusalText(refusal: RefusalName | null | undefined): string {
  switch (refusal) {
    case "wrongPassword":
      return "Wrong password.";
    case "tooManyAttempts":
      return "Too many wrong passwords. Try again later.";
    case "versionMismatch":
      return "This tracker is too old or too new for the server. Update it.";
    case "invalidRoom":
      return "Room names have 1 to 64 characters.";
    case "serverFull":
      return "The server has too many rooms right now. Try again later.";
    case "tooFast":
      return "Too many changes at once: the server closed the connection.";
    case "badMessage":
    case null:
    case undefined:
      return "The server refused to join.";
  }
}

const ADJECTIVES = ["swift", "brave", "hidden", "golden", "silent", "lucky", "wild", "lost"];
const NOUNS = ["fairy", "ocarina", "temple", "rupee", "shield", "lantern", "harp", "compass"];

function pick(words: string[]): string {
  return words[Math.floor(Math.random() * words.length)] ?? words[0] ?? "room";
}

export function randomRoomName(): string {
  return `${pick(ADJECTIVES)}-${pick(NOUNS)}-${Math.floor(Math.random() * 100)}`;
}

function field(label: string, input: HTMLInputElement): HTMLLabelElement {
  const element = document.createElement("label");
  element.append(label, input);
  return element;
}

function input(type: string, value: string): HTMLInputElement {
  const element = document.createElement("input");
  element.type = type;
  element.value = value;
  return element;
}

export interface RoomDialog {
  /** Shows why the server said no, and lets the player try again. */
  refused(message: string): void;
  close(): void;
}

/** Opens the dialog; `join` runs when the player confirms. */
export function openRoomDialog(
  defaults: JoinRequest,
  join: (request: JoinRequest) => void,
): RoomDialog {
  const dialog = document.createElement("dialog");
  dialog.className = "room-dialog";
  const form = document.createElement("form");
  form.method = "dialog";
  const title = document.createElement("h2");
  title.textContent = "Join room";
  const room = input("text", defaults.room);
  room.required = true;
  room.maxLength = 64;
  const random = document.createElement("button");
  random.type = "button";
  random.textContent = "Random name";
  random.addEventListener("click", () => {
    room.value = randomRoomName();
  });
  const password = input("password", defaults.password);
  const name = input("text", defaults.name);
  name.maxLength = 32;
  const info = document.createElement("p");
  info.className = "room-dialog-info";
  info.textContent =
    "Everyone in the room shares items, hints and layouts. If the room exists, its state replaces yours.";
  const error = document.createElement("p");
  error.className = "room-dialog-error";
  error.hidden = true;
  const cancel = document.createElement("button");
  cancel.type = "button";
  cancel.textContent = "Cancel";
  cancel.addEventListener("click", () => dialog.close());
  const confirm = document.createElement("button");
  confirm.type = "submit";
  confirm.textContent = "Join";
  const buttons = document.createElement("div");
  buttons.className = "room-dialog-buttons";
  buttons.append(cancel, confirm);
  form.append(
    title,
    field("Room name", room),
    random,
    field("Password", password),
    field("Your name", name),
    info,
    error,
    buttons,
  );
  dialog.append(form);
  document.body.append(dialog);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    error.hidden = true;
    confirm.disabled = true;
    join({ room: room.value.trim(), password: password.value, name: name.value.trim() });
  });
  dialog.addEventListener("close", () => dialog.remove());
  dialog.showModal();
  room.focus();

  return {
    refused(message: string): void {
      error.textContent = message;
      error.hidden = false;
      confirm.disabled = false;
      password.select();
    },
    close(): void {
      dialog.close();
    },
  };
}
