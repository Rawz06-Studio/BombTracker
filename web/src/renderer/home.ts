// The home screen (docs/07-interface.md §3.1): recent sessions, presets and
// the ways to start. The engine decides what the lists hold; this file only
// draws them.
import type { AssetRef, PresetView, RecentSessionView } from "../engine/tracker_wasm.js";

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

function create<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  element.className = className;
  if (text !== undefined) {
    element.textContent = text;
  }
  return element;
}

function recentLine(session: RecentSessionView, actions: HomeActions): HTMLElement {
  const line = create("li", "home-recent");
  const open = create("button", "home-recent-open");
  open.type = "button";
  open.append(create("span", "home-recent-title", session.title));
  if (session.room) {
    open.append(create("span", "home-recent-room", `room “${session.room}”`));
  }
  open.append(create("span", "home-recent-time", timeAgo(session.savedAt, Date.now())));
  open.addEventListener("click", () => actions.openRecent(session));
  const forget = create("button", "home-recent-forget", "✕");
  forget.type = "button";
  forget.title = "Remove from the list";
  forget.setAttribute("aria-label", `Remove ${session.title} from the list`);
  forget.addEventListener("click", () => actions.forgetRecent(session.id));
  line.append(open, forget);
  return line;
}

function presetCard(preset: PresetView, actions: HomeActions): HTMLElement {
  const card = create("button", "home-preset");
  card.type = "button";
  if (preset.illustration) {
    const art = create("img", "home-preset-art");
    art.src = actions.assetUrl(preset.illustration);
    art.alt = "";
    card.append(art);
  }
  const caption = create("span", "home-preset-caption");
  caption.append(
    create("span", "home-preset-name", preset.name),
    create("span", "home-preset-pack", preset.packName),
  );
  card.append(caption);
  card.addEventListener("click", () => actions.openPreset(preset.id));
  return card;
}

function section(title: string, ...content: HTMLElement[]): HTMLElement {
  const element = create("section", "home-section");
  element.append(create("h2", "home-heading", title), ...content);
  return element;
}

function actionButton(label: string, title: string, onClick: () => void): HTMLButtonElement {
  const element = create("button", "home-action", label);
  element.type = "button";
  element.title = title;
  element.addEventListener("click", onClick);
  return element;
}

export function renderHome(element: HTMLElement, content: HomeContent, actions: HomeActions): void {
  const header = create("header", "home-header");
  const settings = create("button", "home-icon", "⚙");
  settings.type = "button";
  settings.title = "Settings";
  settings.setAttribute("aria-label", "Settings");
  settings.addEventListener("click", actions.openSettings);
  const corner = create("div", "home-corner");
  corner.append(settings, create("span", "home-version", content.version));
  if (content.update !== null) {
    const update = create("button", "home-update", `⟳ ${content.update}`);
    update.type = "button";
    update.title = "A new version is available";
    update.addEventListener("click", actions.showUpdate);
    corner.append(update);
  }
  header.append(create("h1", "home-title", "RawZTracker"), corner);

  const sections: HTMLElement[] = [];
  if (content.recent.length > 0) {
    const list = create("ul", "home-recent-list");
    list.append(...content.recent.map((session) => recentLine(session, actions)));
    sections.push(section("Recent sessions", list));
  }
  const grid = create("div", "home-presets");
  grid.append(...content.presets.map((preset) => presetCard(preset, actions)));
  sections.push(
    section(
      "Presets",
      content.presets.length > 0 ? grid : create("p", "home-empty", "No preset in the packs."),
    ),
  );

  const footer = create("div", "home-actions");
  footer.append(
    actionButton("+ New tracker", "Start with the default layouts", actions.newTracker),
    actionButton("⇄ Join room", "Share a tracker with others", actions.joinRoom),
    actionButton("▦ Packs", "The installed packs and their errors", actions.openPacks),
  );

  const body = create("div", "home-body");
  body.append(...sections, footer);
  element.replaceChildren(header, body);
}
