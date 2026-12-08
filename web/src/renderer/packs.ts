// The packs screen (docs/07-interface.md §3.9): the installed packs and how
// their last reading went, and the store. The engine keeps the statuses and
// decides what the store offers; this file draws them.
import type { PackStatusView, StoreCardView } from "../engine/tracker_wasm.js";
import {
  type BadgeTone,
  badge,
  button,
  card,
  element,
  note,
  problemText,
  screen,
  screenHeader,
  section,
  tabs,
} from "../ui/components.js";
import { brandTitle } from "./brand.js";

export type PacksTab = "installed" | "store";

/** The *Store* tab: its list once downloaded, or why it is not there. */
export type StoreContent =
  | { state: "loading" }
  | { state: "failed"; message: string }
  | { state: "ready"; cards: StoreCardView[]; busy: Set<string> };

export interface PacksContent {
  tab: PacksTab;
  store: StoreContent;
  /** The store packs come from when it is not the official one. */
  unofficialStore: string | null;
  packs: PackStatusView[];
  /** Where each pack folder comes from, by folder. */
  sources: Map<string, "official" | "user">;
  /** The folder where the player adds packs, where there is one. */
  folder: string | null;
}

export interface PacksActions {
  back(): void;
  /** The logo: back to the home screen. */
  home(): void;
  reload(): void;
  openFolder(): void;
  showTab(tab: PacksTab): void;
  /** Installs or updates a pack of the store, with the packs it needs. */
  install(id: string): void;
  uninstall(id: string): void;
  /** The URL of a file of the store, such as an illustration. */
  storeFile(relative: string): string;
  /** Where the store is chosen. */
  openSettings(): void;
}

function plural(count: number, word: string): string {
  return `${count} ${word}${count > 1 ? "s" : ""}`;
}

/** "OK", "2 errors, 1 warning", and whether the pack is not usable. */
function statusText(pack: PackStatusView): { text: string; state: string } {
  if (pack.errors > 0) {
    const counts = [
      plural(pack.errors, "error"),
      ...(pack.warnings > 0 ? [plural(pack.warnings, "warning")] : []),
    ];
    const kept = pack.inUse ? " · last valid version in use" : " · not loaded";
    return { text: counts.join(", ") + kept, state: "error" };
  }
  if (pack.warnings > 0) {
    return { text: plural(pack.warnings, "warning"), state: "warning" };
  }
  return { text: "OK", state: "ok" };
}

const STATUS_TONES: Record<string, BadgeTone> = {
  error: "danger",
  warning: "warning",
  ok: "success",
};

function packCard(pack: PackStatusView, source: "official" | "user" | undefined): HTMLElement {
  const box = card();
  box.classList.add("flex", "flex-col", "gap-2", "p-4");
  const title = element("div", "flex flex-wrap items-center gap-2");
  title.append(element("span", "font-semibold", pack.name ?? pack.folder));
  if (pack.version) {
    title.append(element("span", "text-xs tabular-nums text-fg-subtle", `v${pack.version}`));
  }
  if (source !== undefined) {
    title.append(badge(source, source === "official" ? "accent" : "neutral"));
  }
  box.append(title);
  if (pack.authors.length > 0) {
    box.append(element("span", "text-xs text-fg-subtle", `by ${pack.authors.join(", ")}`));
  }
  if (pack.description) {
    box.append(element("p", "text-sm text-fg-muted", pack.description));
  }
  const status = statusText(pack);
  const state = badge(status.text, STATUS_TONES[status.state] ?? "neutral");
  if (pack.diagnostics.length === 0) {
    box.append(element("div", "pt-1"));
    box.lastElementChild?.append(state);
    return box;
  }
  const details = element("details", "group pt-1");
  const summary = element(
    "summary",
    "flex cursor-pointer list-none items-center gap-2 text-xs text-fg-subtle hover:text-fg-muted",
  );
  summary.append(state, element("span", "", "Show the messages"));
  const messages = element("div", "mt-2 flex flex-col gap-2");
  messages.append(
    ...pack.diagnostics.map((diagnostic) =>
      problemText(diagnostic.fullText, diagnostic.severity === "error" ? "error" : "warning"),
    ),
  );
  details.append(summary, messages);
  box.append(details);
  return box;
}

function installedSection(content: PacksContent, actions: PacksActions): HTMLElement {
  const list = element("div", "grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3");
  list.append(...content.packs.map((pack) => packCard(pack, content.sources.get(pack.folder))));
  const tools: HTMLElement[] = [
    button("Reload", actions.reload, { variant: "ghost", size: "sm", icon: "⟳" }),
  ];
  if (content.folder !== null) {
    tools.push(button("Open folder", actions.openFolder, { variant: "ghost", size: "sm" }));
  }
  const installed = section(
    "Installed",
    tools,
    content.packs.length > 0 ? list : note("No pack found."),
  );
  if (content.folder !== null) {
    installed.append(
      element(
        "p",
        "text-xs text-fg-subtle",
        `Add a pack by copying its folder into ${content.folder}.`,
      ),
    );
  }
  return installed;
}

/** The main button of a store card: what the engine says can be done. */
function storeAction(pack: StoreCardView, busy: boolean, actions: PacksActions): HTMLElement {
  if (busy) {
    const working = button("Installing…", () => {}, { variant: "primary", size: "sm" });
    working.disabled = true;
    return working;
  }
  switch (pack.action) {
    case "install":
      return button("Install", () => actions.install(pack.id), { variant: "primary", size: "sm" });
    case "update":
      return button(`Update to ${pack.version}`, () => actions.install(pack.id), {
        variant: "primary",
        size: "sm",
      });
    case "installed":
      return badge("Installed", "success");
  }
}

function storeCard(pack: StoreCardView, busy: boolean, actions: PacksActions): HTMLElement {
  const box = card();
  box.classList.add("store-card", "flex", "flex-col", "overflow-hidden");
  box.dataset.pack = pack.id;
  if (pack.illustration) {
    const art = element("div", "relative h-28 overflow-hidden bg-ink-850");
    const image = element("img", "absolute right-2 top-0 h-full w-auto object-contain opacity-80");
    image.src = actions.storeFile(pack.illustration);
    image.alt = "";
    image.loading = "lazy";
    art.append(image);
    box.append(art);
  }
  const body = element("div", "flex flex-1 flex-col gap-2 p-4");
  const title = element("div", "flex flex-wrap items-center gap-2");
  title.append(
    element("span", "font-semibold", pack.name),
    element("span", "text-xs tabular-nums text-fg-subtle", `v${pack.version}`),
  );
  body.append(title);
  const by = [...(pack.authors.length > 0 ? [`by ${pack.authors.join(", ")}`] : []), ...pack.games];
  if (by.length > 0) {
    body.append(element("span", "text-xs text-fg-subtle", by.join(" · ")));
  }
  if (pack.description) {
    body.append(element("p", "text-sm text-fg-muted", pack.description));
  }
  if (pack.requires.length > 0) {
    const needs = element("div", "flex flex-wrap items-center gap-1 text-xs text-fg-subtle");
    needs.append(element("span", "", "Needs"), ...pack.requires.map((need) => badge(need)));
    body.append(needs);
  }
  const footer = element("div", "mt-auto flex items-center justify-between gap-2 pt-2");
  footer.append(
    element(
      "span",
      "text-xs text-fg-subtle",
      pack.installedVersion ? `You have ${pack.installedVersion}` : "",
    ),
  );
  const buttons = element("div", "flex items-center gap-1");
  if (pack.removable && !busy) {
    buttons.append(
      button("Uninstall", () => actions.uninstall(pack.id), { variant: "danger", size: "sm" }),
    );
  }
  buttons.append(storeAction(pack, busy, actions));
  footer.append(buttons);
  body.append(footer);
  box.append(body);
  return box;
}

/** A reminder that packs come from an unofficial store; it blocks nothing. */
function unofficialBanner(address: string, actions: PacksActions): HTMLElement {
  const banner = element(
    "div",
    "flex flex-wrap items-center gap-x-3 gap-y-1 rounded-card border border-warning/30 bg-warning/[0.06] px-4 py-2 text-xs text-fg-muted",
  );
  const text = element("span", "min-w-0 flex-1");
  text.append(
    element("span", "font-medium text-warning", "⚠ Unofficial store. "),
    "Packs come from ",
    element("code", "break-all", address),
    ", not from the official BombTracker store.",
  );
  banner.append(text, button("Settings", actions.openSettings, { variant: "ghost", size: "sm" }));
  return banner;
}

function storeSection(store: StoreContent, actions: PacksActions): HTMLElement {
  const retry = button("Refresh", () => actions.showTab("store"), {
    variant: "ghost",
    size: "sm",
    icon: "⟳",
  });
  switch (store.state) {
    case "loading":
      return section("Store", [], note("Loading the store…"));
    case "failed":
      return section("Store", [retry], note(store.message, "danger"));
    case "ready": {
      if (store.cards.length === 0) {
        return section("Store", [retry], note("The store has no pack yet."));
      }
      const list = element("div", "grid grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-3");
      list.append(...store.cards.map((pack) => storeCard(pack, store.busy.has(pack.id), actions)));
      return section("Store", [retry], list);
    }
  }
}

export function renderPacks(
  target: HTMLElement,
  content: PacksContent,
  actions: PacksActions,
): void {
  const header = screenHeader(
    brandTitle("Packs", actions.home),
    button("Back", actions.back, { variant: "ghost", icon: "←" }),
  );
  const bar = tabs<PacksTab>(
    [
      { value: "installed", label: "Installed" },
      { value: "store", label: "Store" },
    ],
    content.tab,
    actions.showTab,
  );
  const shown: HTMLElement =
    content.tab === "installed"
      ? installedSection(content, actions)
      : storeSection(content.store, actions);
  if (content.tab === "store" && content.unofficialStore !== null) {
    // Under the title of the section, above the cards.
    shown.firstElementChild?.after(unofficialBanner(content.unofficialStore, actions));
  }
  const page = screen(header, bar, shown);
  target.replaceChildren(page);
}
