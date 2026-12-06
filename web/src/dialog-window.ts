// The page of a dialog window on the desktop (docs/07-interface.md §5): it
// draws one dialog, filling the window, and sends what the player chose to
// the main window, which keeps every decision.

import type { RoomChoiceInit } from "./dialogs.js";
import type { DialogReply, UpdateInfo } from "./host/host.js";
import { type DialogRequest, dialogWindowSide } from "./host/tauri.js";
import { type JoinRequest, openRoomChoice, openRoomDialog } from "./renderer/room-dialog.js";
import { openTextDialog, type TextQuestion } from "./renderer/simple-dialogs.js";
import { openUpdateDialog } from "./renderer/update-dialog.js";

/** The width of every dialog window, as the dialogs drawn in the page. */
const WIDTH = 420;

function submit(value: unknown): void {
  dialogWindowSide.submit(value).catch((error: unknown) => console.error(error));
}

/** Draws the dialog of `request`; returns what to do with a reply. */
function draw(request: DialogRequest): (reply: DialogReply) => void {
  const init: unknown = JSON.parse(request.init);
  switch (request.kind) {
    case "room": {
      const dialog = openRoomDialog(init as JoinRequest, submit);
      return (reply) => dialog.refused(reply.message);
    }
    case "room-choice":
      openRoomChoice((init as RoomChoiceInit).presets, submit);
      return () => {};
    case "update": {
      let failed: (message: string) => void = () => {};
      openUpdateDialog(init as UpdateInfo, {
        install: () =>
          new Promise<void>((_installed, reject) => {
            failed = (message) => reject(new Error(message));
            submit("install");
          }),
      });
      return (reply) => failed(reply.message);
    }
    case "text":
      openTextDialog(init as TextQuestion, submit);
      return () => {};
  }
}

function close(): void {
  dialogWindowSide.close().catch((error: unknown) => console.error(error));
}

export async function runDialogWindow(): Promise<void> {
  document.documentElement.classList.add("dialog-window");
  // The page of the main window is not part of the dialog.
  for (const part of Array.from(document.body.children)) {
    if (part instanceof HTMLElement) {
      part.style.display = "none";
    }
  }
  const request = await dialogWindowSide.request();
  if (request === null) {
    close();
    return;
  }
  const replied = draw(request);
  dialogWindowSide.onReply(replied);
  const dialog = document.querySelector<HTMLDialogElement>("dialog.ui-dialog");
  // Closing the dialog, by a button or Escape, closes its window. The event
  // does not bubble: catch it on its way down.
  document.addEventListener("close", close, true);
  const height = Math.ceil(dialog?.scrollHeight ?? 0);
  await dialogWindowSide.show(WIDTH, height);
  await growToContent(height);
}

function nextFrame(): Promise<void> {
  return new Promise((resolve) => requestAnimationFrame(() => resolve()));
}

/**
 * On macOS the size given to a window includes its title bar, which crops the
 * bottom of the dialog: once shown, add what the page is missing.
 */
async function growToContent(height: number): Promise<void> {
  await nextFrame();
  await nextFrame();
  const missing = height - window.innerHeight;
  if (missing > 0) {
    await dialogWindowSide.show(WIDTH, height + missing);
  }
}

/** Whether this page is a dialog window; checked before anything starts. */
export function isDialogWindow(): boolean {
  return dialogWindowSide.isDialogWindow();
}
