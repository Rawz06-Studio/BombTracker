// The addresses and the browser history of the screens (docs/07-interface.md
// §2): each place has its own address (/settings, /tracker/<session>,
// /room/<name>…), so the Back and Forward buttons of the browser, and of the
// mouse, move between them, a reload opens the same place again, and the
// address of a room is the link to share.

/** The screens of the app. */
export type Screen = "home" | "new" | "settings" | "packs" | "tracker";

const SCREENS: readonly Screen[] = ["home", "new", "settings", "packs", "tracker"];

/** Where the player is: a screen, and for a tracker its session and room. */
export interface Place {
  screen: Screen;
  /**
   * The id of the saved session on the tracker; null on the other screens,
   * and for a room link not opened yet.
   */
  session: string | null;
  /** The room of the tracker, whose link is its address; null when alone. */
  room: string | null;
}

/** What each history entry remembers. */
interface Entry extends Place {
  /** Its place in the history of this tab, 0 for the first screen. */
  index: number;
}

/**
 * Draws a place. Returns the place actually shown, which may differ (a session
 * that is no longer saved shows the home screen), or `null` when the player
 * refused to leave the current one.
 */
export type ShowPlace = (place: Place) => Promise<Place | null>;

/** The home screen. */
export const HOME: Place = { screen: "home", session: null, room: null };

/** A screen other than the tracker. */
export function screenPlace(screen: Exclude<Screen, "tracker">): Place {
  return { screen, session: null, room: null };
}

/** The tracker of a session, in a room or alone. */
export function trackerOf(session: string | null, room: string | null): Place {
  return { screen: "tracker", session, room };
}

/** A session id as the app makes them: letters, digits and dashes. */
const SESSION_ID = /^[a-z0-9-]+$/;

function entryOf(state: unknown): Entry | null {
  if (typeof state !== "object" || state === null) {
    return null;
  }
  const { screen, session, room, index } = state as Partial<Entry>;
  if (typeof index !== "number" || !SCREENS.some((known) => known === screen)) {
    return null;
  }
  return { screen: screen as Screen, session: session ?? null, room: room ?? null, index };
}

/**
 * The path of each screen but the tracker, whose address names its session or
 * its room. The server answers all of them with the app (crates/server).
 */
const PATHS: Record<Exclude<Screen, "tracker">, string> = {
  home: "/",
  new: "/new",
  settings: "/settings",
  packs: "/packs",
};

/** The address of a room: its link (docs/06-architecture.md §6.3). */
export function roomPath(room: string): string {
  return `/room/${encodeURIComponent(room)}`;
}

function urlOf(place: Place): string {
  if (place.screen !== "tracker") {
    return PATHS[place.screen];
  }
  if (place.room !== null) {
    return roomPath(place.room);
  }
  return place.session === null ? PATHS.home : `/tracker/${encodeURIComponent(place.session)}`;
}

/** The last part of `path` after `prefix`, decoded; null if it is not one. */
function nameAfter(prefix: string, path: string): string | null {
  if (!path.startsWith(prefix)) {
    return null;
  }
  const rest: string = path.slice(prefix.length);
  if (rest === "" || rest.includes("/")) {
    return null;
  }
  try {
    return decodeURIComponent(rest);
  } catch {
    return null;
  }
}

/** The place of the address the page was opened at; home if it is none. */
export function placeAtAddress(): Place {
  // The links of the first versions: /?room=<name>.
  const oldRoomLink = new URLSearchParams(window.location.search).get("room");
  if (oldRoomLink) {
    return trackerOf(null, oldRoomLink);
  }
  const path: string = window.location.pathname.replace(/\/+$/, "") || "/";
  const room = nameAfter("/room/", path);
  if (room !== null) {
    return trackerOf(null, room);
  }
  const session = nameAfter("/tracker/", path);
  if (session !== null) {
    return SESSION_ID.test(session) ? trackerOf(session, null) : HOME;
  }
  for (const screen of ["home", "new", "settings", "packs"] as const) {
    if (PATHS[screen] === path) {
      return screenPlace(screen);
    }
  }
  return HOME;
}

function samePlace(left: Place, right: Place): boolean {
  return left.screen === right.screen && left.session === right.session && left.room === right.room;
}

export class Navigation {
  private current: Entry = { ...HOME, index: 0 };
  /** Set while the history moves back to where the player refused to leave. */
  private restoring = false;

  constructor(private readonly show: ShowPlace) {
    window.addEventListener("popstate", (event) => {
      this.moved(entryOf(event.state));
    });
  }

  /** The first place, replacing the address the page was opened at. */
  async start(place: Place): Promise<void> {
    const shown = (await this.show(place)) ?? HOME;
    this.current = { ...shown, index: 0 };
    window.history.replaceState(this.current, "", urlOf(shown));
  }

  /** Shows a new place, as a new history entry. */
  async go(place: Place): Promise<void> {
    if (samePlace(place, this.current)) {
      return;
    }
    const shown = await this.show(place);
    if (shown === null) {
      return;
    }
    this.current = { ...shown, index: this.current.index + 1 };
    window.history.pushState(this.current, "", urlOf(shown));
  }

  /** Changes the address of the place on screen, such as a tracker joining a room. */
  replace(place: Place): void {
    if (samePlace(place, this.current)) {
      return;
    }
    this.current = { ...place, index: this.current.index };
    window.history.replaceState(this.current, "", urlOf(place));
  }

  /** The Back button of a screen: the previous entry, or home on the first one. */
  back(): void {
    if (this.current.index > 0) {
      window.history.back();
    } else {
      this.go(HOME).catch((error: unknown) => console.error(error));
    }
  }

  /** Puts the address back on the place the player refused to leave. */
  private stay(wanted: Entry): void {
    const steps: number = this.current.index - wanted.index;
    if (steps === 0) {
      window.history.replaceState(this.current, "", urlOf(this.current));
      return;
    }
    this.restoring = true;
    window.history.go(steps);
  }

  private moved(target: Entry | null): void {
    if (this.restoring) {
      this.restoring = false;
      return;
    }
    // An entry of another page or of an older version: go home.
    const wanted: Entry = target ?? { ...HOME, index: this.current.index };
    this.show(wanted)
      .then((shown) => {
        if (shown === null) {
          this.stay(wanted);
          return;
        }
        this.current = { ...shown, index: wanted.index };
        if (!samePlace(shown, wanted) || target === null) {
          window.history.replaceState(this.current, "", urlOf(shown));
        }
      })
      .catch((error: unknown) => console.error(error));
  }
}
