// The packs screen (docs/07-interface.md §3.9): the installed packs and how
// their last reading went. The engine keeps the statuses; this file draws them.
import type { PackStatusView } from "../engine/tracker_wasm.js";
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
} from "../ui/components.js";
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

export function renderPacks(
  target: HTMLElement,
  content: PacksContent,
  actions: PacksActions,
): void {
  const header = screenHeader(
    brandTitle("Packs", actions.home),
    button("Back", actions.back, { variant: "ghost", icon: "←" }),
  );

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
  target.replaceChildren(screen(header, installed));
}
