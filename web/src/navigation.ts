// The browser history of the screens (docs/07-interface.md §2): each screen
// shown is an entry, at the same address, so the Back and Forward buttons of
// the browser, and of the mouse, move between them.

/** The screens of the app. */
export type Screen = "home" | "new" | "settings" | "packs" | "tracker";

const SCREENS: readonly Screen[] = ["home", "new", "settings", "packs", "tracker"];

/** What each history entry remembers. */
interface Entry {
  screen: Screen;
  /** Its place in the history of this tab, 0 for the first screen. */
  index: number;
}

/**
 * Draws a screen. Returns the screen actually shown, which may differ (a
 * tracker whose session has ended shows the home screen), or `null` when the
 * player refused to leave the current one.
 */
export type ShowScreen = (screen: Screen) => Promise<Screen | null>;

function entryOf(state: unknown): Entry | null {
  if (typeof state !== "object" || state === null) {
    return null;
  }
  const { screen, index } = state as Partial<Entry>;
  if (typeof index !== "number" || !SCREENS.some((known) => known === screen)) {
    return null;
  }
  return { screen: screen as Screen, index };
}

/**
 * The address every entry keeps: the page, with its `?room=` if any. The
 * screen lives in the entry's state only: a reload always opens the home
 * screen (docs/07-interface.md §3.1), so an address per screen would serve
 * nothing. A `#` from an older version is dropped.
 */
function pageUrl(): string {
  return `${window.location.pathname}${window.location.search}`;
}

export class Navigation {
  private current: Entry = { screen: "home", index: 0 };
  /** Set while the history moves back to where the player refused to leave. */
  private restoring = false;

  constructor(private readonly show: ShowScreen) {
    window.addEventListener("popstate", (event) => {
      this.moved(entryOf(event.state));
    });
  }

  /** The first screen, replacing whatever address the page was opened with. */
  async start(screen: Screen): Promise<void> {
    const shown = (await this.show(screen)) ?? "home";
    this.current = { screen: shown, index: 0 };
    window.history.replaceState(this.current, "", pageUrl());
  }

  /** Shows a new screen, as a new history entry. */
  async go(screen: Screen): Promise<void> {
    if (screen === this.current.screen) {
      return;
    }
    const shown = await this.show(screen);
    if (shown === null) {
      return;
    }
    this.current = { screen: shown, index: this.current.index + 1 };
    window.history.pushState(this.current, "", pageUrl());
  }

  /** The Back button of a screen: the previous entry, or home on the first one. */
  back(): void {
    if (this.current.index > 0) {
      window.history.back();
    } else {
      this.go("home").catch((error: unknown) => console.error(error));
    }
  }

  /** Puts the address back on the screen the player refused to leave. */
  private stay(wanted: Entry): void {
    const steps: number = this.current.index - wanted.index;
    if (steps === 0) {
      window.history.replaceState(this.current, "", pageUrl());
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
    const wanted: Entry = target ?? { screen: "home", index: this.current.index };
    this.show(wanted.screen)
      .then((shown) => {
        if (shown === null) {
          this.stay(wanted);
          return;
        }
        this.current = { screen: shown, index: wanted.index };
        if (shown !== wanted.screen || target === null) {
          window.history.replaceState(this.current, "", pageUrl());
        }
      })
      .catch((error: unknown) => console.error(error));
  }
}
