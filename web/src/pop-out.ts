// Ctrl+L in the browser: the tracker moves into a small window of its own,
// without the browser's bars, and stays in its room (docs/07-interface.md
// §3.3). The tab goes back to the home screen.
//
// The new window reads what to join from the session storage, which the
// browser copies into a window opened by window.open: the password never
// goes to the disk.
import type { JoinRequest } from "./renderer/room-dialog.js";

const HANDOFF_KEY = "bombtracker.popOut";

/** What the small window takes over: a session, and its room if any. */
interface Handoff {
  session: string;
  join: JoinRequest | null;
}

/** The address the small window opens, once the session is saved. */
export function popOutAddress(session: string): string {
  return `/tracker/${encodeURIComponent(session)}`;
}

/**
 * Opens an empty small window of `width` × `height` for `session`, which will
 * join `join`; null when the browser blocked it. Must run during the key
 * press: browsers only allow windows opened by the player.
 */
export function openPopOut(
  session: string,
  join: JoinRequest | null,
  width: number,
  height: number,
): Window | null {
  const handoff: Handoff = { session, join };
  window.sessionStorage.setItem(HANDOFF_KEY, JSON.stringify(handoff));
  const features = `popup=yes,width=${Math.ceil(width)},height=${Math.ceil(height)}`;
  const opened = window.open("about:blank", `bombtracker-${session}`, features);
  window.sessionStorage.removeItem(HANDOFF_KEY);
  return opened;
}

/** In the small window: the room to join for `session`, taken once.
 * Undefined when this window was not opened for it. */
export function takePopOut(session: string): JoinRequest | null | undefined {
  const text = window.sessionStorage.getItem(HANDOFF_KEY);
  if (text === null) {
    return undefined;
  }
  window.sessionStorage.removeItem(HANDOFF_KEY);
  try {
    const handoff = JSON.parse(text) as Handoff;
    return handoff.session === session ? handoff.join : undefined;
  } catch {
    return undefined;
  }
}
