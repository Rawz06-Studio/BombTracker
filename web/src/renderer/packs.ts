// The packs screen (docs/07-interface.md §3.9): the installed packs and how
// their last reading went. The engine keeps the statuses; this file draws them.
import type { PackStatusView } from "../engine/tracker_wasm.js";
import { brandTitle } from "./brand.js";

export interface PacksContent {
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

function packCard(pack: PackStatusView, source: "official" | "user" | undefined): HTMLElement {
  const card = create("article", "pack-card");
  const title = create("div", "pack-title");
  title.append(create("span", "pack-name", pack.name ?? pack.folder));
  if (pack.version) {
    title.append(create("span", "pack-version", `v${pack.version}`));
  }
  if (source !== undefined) {
    title.append(create("span", `pack-badge pack-badge-${source}`, source));
  }
  card.append(title);
  if (pack.authors.length > 0) {
    card.append(create("span", "pack-authors", `by ${pack.authors.join(", ")}`));
  }
  if (pack.description) {
    card.append(create("p", "pack-description", pack.description));
  }
  const status = statusText(pack);
  const line = create("span", `pack-status pack-status-${status.state}`, `● ${status.text}`);
  if (pack.diagnostics.length === 0) {
    card.append(line);
    return card;
  }
  const details = create("details", "pack-diagnostics");
  const summary = create("summary", "");
  summary.append(line);
  details.append(
    summary,
    ...pack.diagnostics.map((diagnostic) =>
      create("pre", `diagnostic diagnostic-${diagnostic.severity}`, diagnostic.fullText),
    ),
  );
  card.append(details);
  return card;
}

export function renderPacks(
  element: HTMLElement,
  content: PacksContent,
  actions: PacksActions,
): void {
  const back = create("button", "home-action", "← Back");
  back.type = "button";
  back.addEventListener("click", actions.back);
  const header = create("header", "home-header");
  header.append(brandTitle("Packs", actions.home), back);

  const list = create("div", "pack-list");
  list.append(...content.packs.map((pack) => packCard(pack, content.sources.get(pack.folder))));

  const reload = create("button", "home-action", "⟳ Reload packs");
  reload.type = "button";
  reload.addEventListener("click", actions.reload);
  const buttons = create("div", "home-actions");
  buttons.append(reload);
  const footer = create("section", "home-section");
  if (content.folder !== null) {
    const open = create("button", "home-action", "Open packs folder");
    open.type = "button";
    open.addEventListener("click", actions.openFolder);
    buttons.append(open);
    footer.append(
      create("p", "settings-help", `Add a pack by copying its folder into ${content.folder}.`),
    );
  }
  footer.prepend(buttons);

  const body = create("div", "home-body");
  body.append(
    content.packs.length > 0 ? list : create("p", "home-empty", "No pack found."),
    footer,
  );
  element.replaceChildren(header, body);
}
