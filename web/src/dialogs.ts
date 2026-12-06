// Every dialog of the app, wherever it runs: drawn in the page on the web,
// the system's boxes and real windows on the desktop (docs/07-interface.md
// §5). The rest of the app asks here and never knows which it got.
import type {
  DialogKind,
  DialogReply,
  DialogWindow,
  NativeDialogs,
  UpdateInfo,
} from "./host/host.js";
import {
  openRoomChoice as drawRoomChoice,
  openRoomDialog as drawRoomDialog,
  type JoinRequest,
  type RoomDialog,
  type RoomPresetChoice,
} from "./renderer/room-dialog.js";
import {
  confirmDialog,
  messageDialog,
  openTextDialog,
  type TextQuestion,
} from "./renderer/simple-dialogs.js";
import {
  openUpdateDialog as drawUpdateDialog,
  type UpdateActions,
} from "./renderer/update-dialog.js";

/** The system's dialogs, once the app knows its host; none on the web. */
let native: NativeDialogs | null = null;

export function useNativeDialogs(dialogs: NativeDialogs | null): void {
  native = dialogs;
}

/** Asks the player to confirm `text`; resolves with their answer. */
export function confirmAction(text: string, okLabel: string): Promise<boolean> {
  return native === null ? confirmDialog(text, okLabel) : native.ask(text, okLabel);
}

/** Tells the player something. */
export function tell(text: string): Promise<void> {
  return native === null ? messageDialog(text) : native.message(text);
}

/** What the dialog windows start with, one shape per kind. */
export interface RoomChoiceInit {
  presets: RoomPresetChoice[];
}

/** Opens a dialog window and hands its events to `submitted` and `closed`;
 * the returned window is ready once the promise resolves. */
function inWindow(
  dialogs: NativeDialogs,
  kind: DialogKind,
  title: string,
  init: unknown,
  submitted: (value: unknown, window: Promise<DialogWindow>) => void,
  closed: () => void,
): Promise<DialogWindow> {
  // The main window takes no input while the dialog window is open. Tauri
  // cannot disable it on macOS without freezing the dialog too.
  const blocker = document.createElement("div");
  blocker.className = "dialog-blocker";
  document.body.append(blocker);
  const unblocked = () => {
    blocker.remove();
    closed();
  };
  let ready: (window: DialogWindow) => void = () => {};
  const opened = new Promise<DialogWindow>((resolve) => {
    ready = resolve;
  });
  dialogs
    .openWindow(kind, title, init, {
      submitted: (value) => submitted(value, opened),
      closed: unblocked,
    })
    .then(ready)
    .catch((error: unknown) => {
      console.error("Cannot open the dialog window", error);
      unblocked();
    });
  return opened;
}

function reply(window: Promise<DialogWindow>, answer: DialogReply): void {
  window.then((opened) => opened.reply(answer)).catch((error: unknown) => console.error(error));
}

function closeWindow(window: Promise<DialogWindow>): void {
  window.then((opened) => opened.close()).catch((error: unknown) => console.error(error));
}

/** *Create room* or *Join room*; see `renderer/room-dialog.ts`. */
export function openRoomDialog(
  defaults: JoinRequest,
  join: (request: JoinRequest) => void,
  cancelled: () => void = () => {},
): RoomDialog {
  if (native === null) {
    return drawRoomDialog(defaults, join, cancelled);
  }
  let joined = false;
  const title = defaults.mode === "create" ? "Create room" : "Join room";
  const window = inWindow(
    native,
    "room",
    title,
    defaults,
    (value) => join(value as JoinRequest),
    () => {
      if (!joined) {
        cancelled();
      }
    },
  );
  return {
    refused: (message) => reply(window, { type: "refused", message }),
    close: () => {
      joined = true;
      closeWindow(window);
    },
  };
}

/** What a new room shares; see `renderer/room-dialog.ts`. */
export function openRoomChoice(
  presets: RoomPresetChoice[],
  choose: (choice: { preset: string } | "composition") => void,
): void {
  if (native === null) {
    drawRoomChoice(presets, choose);
    return;
  }
  const init: RoomChoiceInit = { presets };
  inWindow(
    native,
    "room-choice",
    "Create room",
    init,
    (value, window) => {
      closeWindow(window);
      choose(value as { preset: string } | "composition");
    },
    () => {},
  );
}

/** The update offer; see `renderer/update-dialog.ts`. */
export function openUpdateDialog(update: UpdateInfo, actions: UpdateActions): void {
  if (native === null) {
    drawUpdateDialog(update, actions);
    return;
  }
  inWindow(
    native,
    "update",
    "Update available",
    update,
    (_value, window) => {
      // The app restarts once installed: only a failure needs an answer.
      actions
        .install()
        .catch((error: unknown) => reply(window, { type: "refused", message: String(error) }));
    },
    () => {},
  );
}

/** Asks for one line of text, such as the name of a preset. */
export function askText(question: TextQuestion): Promise<string | null> {
  return new Promise((resolve) => {
    let answered = false;
    if (native === null) {
      const dialog = openTextDialog(question, (text) => {
        answered = true;
        resolve(text);
      });
      // The close event comes after `answer`, which runs as the dialog closes.
      dialog.addEventListener("close", () => {
        if (!answered) {
          resolve(null);
        }
      });
      return;
    }
    inWindow(
      native,
      "text",
      question.title,
      question,
      (value, window) => {
        answered = true;
        closeWindow(window);
        resolve(String(value));
      },
      () => {
        if (!answered) {
          resolve(null);
        }
      },
    );
  });
}
