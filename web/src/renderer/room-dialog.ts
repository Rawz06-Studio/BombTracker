// The "Create room" and "Join room" dialogs (docs/07-interface.md §3.6).
import type { JoinModeName, RefusalName } from "../engine/tracker_wasm.js";
import { button, card, dialogShell, element, field, textInput } from "../ui/components.js";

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
  const creating = defaults.mode === "create";
  const { dialog, form, buttons } = dialogShell(creating ? "Create room" : "Join room");
  dialog.classList.add("room-dialog");
  const room = textInput(defaults.room);
  room.required = true;
  room.maxLength = 64;
  const roomLine = element("div", "flex gap-2");
  roomLine.append(room);
  if (creating) {
    roomLine.append(
      button(
        "",
        () => {
          room.value = randomRoomName();
        },
        { icon: "⚄", title: "Random name" },
      ),
    );
  }
  const password = textInput(defaults.password, "password");
  password.placeholder = creating ? "None: anyone can join" : "";
  // A browser would fill in a saved password, and protect the room unasked.
  password.autocomplete = "new-password";
  const name = textInput(defaults.name);
  name.maxLength = 32;
  const info = element(
    "p",
    "text-sm text-fg-muted",
    creating
      ? "Everyone who joins shares this tracker: items, hints and layouts."
      : "Everyone in the room shares items, hints and layouts. The room's tracker replaces yours.",
  );
  const error = element(
    "p",
    "room-dialog-error rounded-control bg-danger/10 px-3 py-2 text-sm text-danger",
  );
  error.hidden = true;
  const cancel = button("Cancel", () => dialog.close(), { variant: "ghost" });
  const confirm = button(creating ? "Create" : "Join", () => {}, { variant: "primary" });
  confirm.type = "submit";
  buttons.append(cancel, confirm);
  const roomField = field("Room name", roomLine);
  form.append(
    info,
    roomField,
    field(creating ? "Password (optional)" : "Password, if the room has one", password),
    field("Your name", name),
    error,
    buttons,
  );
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
  const { dialog, form, buttons } = dialogShell("Create room");
  dialog.classList.add("room-dialog");
  const choiceButton = (label: string, detail: string, onClick: () => void): HTMLElement => {
    const option = card(() => {
      dialog.close();
      onClick();
    });
    option.classList.add("room-choice-option", "flex", "flex-col", "gap-0.5", "px-4", "py-3");
    option.append(
      element("span", "font-medium", label),
      element("span", "text-xs text-fg-subtle", detail),
    );
    return option;
  };
  const options = element(
    "div",
    "flex max-h-[var(--dialog-scroll,50vh)] flex-col gap-2 overflow-auto p-0.5",
  );
  options.append(
    ...presets.map((preset) =>
      choiceButton(preset.name, preset.packName, () => choose({ preset: preset.id })),
    ),
    choiceButton("Choose layouts…", "Your own composition", () => choose("composition")),
  );
  buttons.append(button("Cancel", () => dialog.close(), { variant: "ghost" }));
  form.append(
    element("p", "text-sm text-fg-muted", "Which tracker does the room share?"),
    options,
    buttons,
  );
  document.body.append(dialog);
  dialog.showModal();
  (options.firstElementChild as HTMLElement | null)?.focus();
}
