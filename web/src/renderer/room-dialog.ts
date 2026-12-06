// The "Create room" and "Join room" dialogs (docs/07-interface.md §3.6).
import type { JoinModeName, RefusalName } from "../engine/tracker_wasm.js";

export interface JoinRequest {
  room: string;
  password: string;
  name: string;
  /** Create a room, join an open one, or come back to the room of a session. */
  mode: JoinModeName;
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
    case "roomExists":
      return "A room of that name is already open. Choose another name, or join it.";
    case "noSuchRoom":
      return "No open room has that name. Check it, or create the room.";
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

/** Opens the dialog; `join` runs when the player confirms, `cancelled` when
 * the dialog closes without joining. */
export function openRoomDialog(
  defaults: JoinRequest,
  join: (request: JoinRequest) => void,
  cancelled: () => void = () => {},
): RoomDialog {
  let joined = false;
  const dialog = document.createElement("dialog");
  dialog.className = "room-dialog";
  const form = document.createElement("form");
  form.method = "dialog";
  const creating = defaults.mode === "create";
  const title = document.createElement("h2");
  title.textContent = creating ? "Create room" : "Join room";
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
  password.placeholder = creating ? "None" : "";
  // A browser would fill in a saved password, and protect the room unasked.
  password.autocomplete = "new-password";
  const name = input("text", defaults.name);
  name.maxLength = 32;
  const info = document.createElement("p");
  info.className = "room-dialog-info";
  info.textContent = creating
    ? "Everyone who joins shares this tracker: items, hints and layouts. Leave the password empty for an open room."
    : "Everyone in the room shares items, hints and layouts. The room's tracker replaces yours.";
  const error = document.createElement("p");
  error.className = "room-dialog-error";
  error.hidden = true;
  const cancel = document.createElement("button");
  cancel.type = "button";
  cancel.textContent = "Cancel";
  cancel.addEventListener("click", () => dialog.close());
  const confirm = document.createElement("button");
  confirm.type = "submit";
  confirm.textContent = creating ? "Create" : "Join";
  const buttons = document.createElement("div");
  buttons.className = "room-dialog-buttons";
  buttons.append(cancel, confirm);
  form.append(
    title,
    field("Room name", room),
    ...(creating ? [random] : []),
    field(creating ? "Password (optional)" : "Password, if the room has one", password),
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
    join({
      room: room.value.trim(),
      password: password.value,
      name: name.value.trim(),
      mode: defaults.mode,
    });
  });
  dialog.addEventListener("close", () => {
    dialog.remove();
    if (!joined) {
      cancelled();
    }
  });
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
      joined = true;
      dialog.close();
    },
  };
}

/** A preset the player can open before joining a room. */
export interface RoomPresetChoice {
  id: string;
  name: string;
  packName: string;
}

/**
 * Asks what a new room shares: a preset, or a free composition
 * (docs/07-interface.md §3.1).
 */
export function openRoomChoice(
  presets: RoomPresetChoice[],
  choose: (choice: { preset: string } | "composition") => void,
): void {
  const dialog = document.createElement("dialog");
  dialog.className = "room-dialog room-choice";
  const form = document.createElement("form");
  form.method = "dialog";
  const title = document.createElement("h2");
  title.textContent = "Create room";
  const info = document.createElement("p");
  info.className = "room-dialog-info";
  info.textContent = "Which tracker does the room share?";
  const choiceButton = (label: string, detail: string, onClick: () => void): HTMLButtonElement => {
    const button = document.createElement("button");
    button.type = "button";
    button.className = "room-choice-option";
    const name = document.createElement("strong");
    name.textContent = label;
    const small = document.createElement("small");
    small.textContent = detail;
    button.append(name, small);
    button.addEventListener("click", () => {
      dialog.close();
      onClick();
    });
    return button;
  };
  const options = presets.map((preset) =>
    choiceButton(preset.name, preset.packName, () => choose({ preset: preset.id })),
  );
  const free = choiceButton("Choose layouts…", "Your own composition", () => choose("composition"));
  free.classList.add("room-choice-free");
  const cancel = document.createElement("button");
  cancel.type = "button";
  cancel.textContent = "Cancel";
  cancel.addEventListener("click", () => dialog.close());
  const buttons = document.createElement("div");
  buttons.className = "room-dialog-buttons";
  buttons.append(cancel);
  form.append(title, info, ...options, free, buttons);
  dialog.append(form);
  document.body.append(dialog);
  dialog.addEventListener("close", () => dialog.remove());
  dialog.showModal();
  options[0]?.focus();
}
