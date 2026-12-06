// The home screen (docs/07-interface.md §3.1): recent sessions, presets and
// the ways to start. The engine decides what the lists hold; this file only
// draws them.
import type {
  AssetRef,
  OpenRoomView,
  PresetView,
  RecentSessionView,
} from "../engine/tracker_wasm.js";
import {
  badge,
  button,
  card,
  element,
  iconButton,
  note,
  screen,
  screenHeader,
  section,
} from "../ui/components.js";
import { brandTitle } from "./brand.js";

export interface HomeContent {
  version: string;
  /** A newer version the player can install, if one was found. */
  update: string | null;
  recent: RecentSessionView[];
  presets: PresetView[];
}

export interface HomeActions {
  openPreset(id: string): void;
  openRecent(session: RecentSessionView): void;
  forgetRecent(id: string): void;
  newTracker(): void;
  joinRoom(): void;
  createRoom(): void;
  /** The logo: the home screen again. */
  home(): void;
  /** The open rooms of the server; rejects when it cannot be reached. */
  loadOpenRooms(): Promise<OpenRoomView[]>;
  openRoom(name: string): void;
  openSettings(): void;
  showUpdate(): void;
  openPacks(): void;
  assetUrl(asset: AssetRef): string;
}

const relativeTime = new Intl.RelativeTimeFormat("en", { numeric: "auto" });

/** The steps of "2 hours ago": each unit and how many milliseconds it lasts. */
const TIME_UNITS: [Intl.RelativeTimeFormatUnit, number][] = [
  ["year", 365 * 24 * 3600 * 1000],
  ["month", 30 * 24 * 3600 * 1000],
  ["week", 7 * 24 * 3600 * 1000],
  ["day", 24 * 3600 * 1000],
  ["hour", 3600 * 1000],
  ["minute", 60 * 1000],
];

/** "2 hours ago", "yesterday", "just now". */
export function timeAgo(savedAt: number, now: number): string {
  const elapsed = now - savedAt;
  for (const [unit, length] of TIME_UNITS) {
    if (elapsed >= length) {
      return relativeTime.format(-Math.floor(elapsed / length), unit);
    }
  }
  return "just now";
}

function recentLine(session: RecentSessionView, actions: HomeActions): HTMLElement {
  const line = element("li", "group relative");
  const open = card(() => actions.openRecent(session));
  open.classList.add("flex", "items-center", "gap-3", "px-4", "py-3", "pr-12");
  const title = element("span", "flex min-w-0 flex-1 items-center gap-2");
  title.append(element("span", "truncate font-medium", session.title));
  if (session.room) {
    title.append(badge(`room ${session.room}`, "accent"));
  }
  open.append(
    title,
    element("span", "shrink-0 text-xs text-fg-subtle", timeAgo(session.savedAt, Date.now())),
  );
  const forget = iconButton("✕", `Remove ${session.title} from the list`, () =>
    actions.forgetRecent(session.id),
  );
  forget.classList.add(
    "absolute",
    "right-2",
    "top-1/2",
    "-translate-y-1/2",
    "opacity-0",
    "group-hover:opacity-100",
    "focus-visible:opacity-100",
  );
  line.append(open, forget);
  return line;
}

function openRoomLine(room: OpenRoomView, actions: HomeActions): HTMLElement {
  const line = element("li", "");
  const open = card(() => actions.openRoom(room.name));
  open.classList.add("flex", "items-center", "gap-3", "px-4", "py-3");
  open.title = `Join “${room.name}”`;
  const name = element("span", "flex min-w-0 flex-1 items-center gap-2");
  name.append(element("span", "truncate font-medium", room.name));
  if (room.protected) {
    name.append(badge("🔒 password", "neutral"));
  }
  if (room.title) {
    name.append(element("span", "truncate text-sm text-fg-muted", room.title));
  }
  open.append(name);
  if (room.participants !== undefined && room.participants !== null) {
    const people = room.participants === 1 ? "1 player" : `${room.participants} players`;
    open.append(badge(people, room.participants > 0 ? "success" : "neutral"));
  }
  line.append(open);
  return line;
}

/** The online sessions: filled once the server answers (docs/07-interface.md §3.1). */
function openRoomsSection(actions: HomeActions): HTMLElement {
  const content = element("div", "");
  const refresh = iconButton("⟳", "Refresh the open rooms", () => load());
  const load = (): void => {
    refresh.disabled = true;
    content.replaceChildren(note("Looking for open rooms…"));
    actions
      .loadOpenRooms()
      .then((rooms) => {
        if (rooms.length === 0) {
          content.replaceChildren(note("No room is open right now."));
          return;
        }
        const list = element("ul", "flex flex-col gap-2");
        list.append(...rooms.map((room) => openRoomLine(room, actions)));
        content.replaceChildren(list);
      })
      .catch(() => {
        content.replaceChildren(note("The room server cannot be reached.", "danger"));
      })
      .finally(() => {
        refresh.disabled = false;
      });
  };
  load();
  return section("Online sessions", [refresh], content);
}

function presetCard(preset: PresetView, actions: HomeActions): HTMLElement {
  const created = card(() => actions.openPreset(preset.id));
  created.classList.add("group", "relative", "aspect-[16/9]", "overflow-hidden");
  if (preset.illustration) {
    const art = element(
      "img",
      "absolute inset-0 h-full w-full object-cover object-right opacity-70 transition-[opacity,transform] duration-300 ease-smooth group-hover:scale-[1.03] group-hover:opacity-90 motion-reduce:transition-none",
    );
    art.src = actions.assetUrl(preset.illustration);
    art.alt = "";
    art.draggable = false;
    created.append(art);
  }
  created.append(
    element("span", "absolute inset-0 bg-gradient-to-t from-ink-950 via-ink-950/50 to-transparent"),
  );
  const caption = element("span", "absolute inset-x-0 bottom-0 flex flex-col gap-0.5 p-4");
  caption.append(
    element("span", "text-base font-semibold leading-tight", preset.name),
    element("span", "text-xs text-fg-muted", preset.packName),
  );
  created.append(caption);
  return created;
}

export function renderHome(target: HTMLElement, content: HomeContent, actions: HomeActions): void {
  const corner: HTMLElement[] = [];
  if (content.update !== null) {
    corner.push(
      button(`Update to ${content.update}`, actions.showUpdate, {
        variant: "ghost",
        size: "sm",
        icon: "⟳",
        title: "A new version is available",
      }),
    );
  }
  corner.push(
    element("span", "px-2 text-xs tabular-nums text-fg-subtle", content.version),
    iconButton("⚙", "Settings", actions.openSettings),
  );
  const header = screenHeader(brandTitle("BombTracker", actions.home), ...corner);

  const start = element("div", "flex flex-wrap items-center gap-2");
  start.append(
    button("New tracker", actions.newTracker, {
      variant: "primary",
      icon: "+",
      title: "Start with the default layouts",
    }),
    button("Create room", actions.createRoom, {
      icon: "◎",
      title: "Share a new tracker with others",
    }),
    button("Join room", actions.joinRoom, { icon: "⇄", title: "Join a room someone opened" }),
    button("Packs", actions.openPacks, {
      variant: "ghost",
      icon: "▦",
      title: "The installed packs and their errors",
    }),
  );

  const sections: HTMLElement[] = [start];
  if (content.recent.length > 0) {
    const list = element("ul", "flex flex-col gap-2");
    list.append(...content.recent.map((session) => recentLine(session, actions)));
    sections.push(section("Recent sessions", [], list));
  }
  sections.push(openRoomsSection(actions));
  const grid = element("div", "grid grid-cols-[repeat(auto-fill,minmax(240px,1fr))] gap-3");
  grid.append(...content.presets.map((preset) => presetCard(preset, actions)));
  sections.push(
    section(
      "Presets",
      [],
      content.presets.length > 0 ? grid : note("No pack yet: install one from Packs › Store."),
    ),
  );

  target.replaceChildren(screen(header, ...sections));
}
