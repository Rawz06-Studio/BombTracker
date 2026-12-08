// The settings screen (docs/07-interface.md §3.8). The engine checks and keeps
// every value; this file draws the fields and passes what the player types.

import { confirmAction } from "../dialogs.js";
import type { KeyInput, ShortcutEntryView, ShortcutName } from "../engine/tracker_wasm.js";
import {
  button,
  card,
  checkbox,
  element,
  screen,
  screenHeader,
  section,
  select,
  textInput,
} from "../ui/components.js";
import { brandTitle } from "./brand.js";

export interface SettingsContent {
  playerName: string;
  /** The server of the settings; empty for the official one. */
  server: string;
  /** The address used when the setting is empty. */
  officialServer: string;
  /** The pack store of the settings; empty for the official one. */
  store: string;
  /** The store used when the setting is empty. */
  officialStore: string;
  /** The folder where the player adds packs, where there is one. */
  packsFolder: string | null;
  /** Whether the window stays on top; null where the app has no window. */
  alwaysOnTop: boolean | null;
  /** Whether updates are looked for at start; null where the host has none. */
  checkUpdates: boolean | null;
  /** Whether the toolbar shows on hover, as well as with Escape. */
  toolbarOnHover: boolean;
  version: string;
}

export interface SettingsActions {
  back(): void;
  /** The logo: back to the home screen. */
  home(): void;
  setPlayerName(name: string): void;
  /** Returns why the address was refused, if it was. */
  setServer(address: string): string | undefined;
  /** The store as the engine kept it, or why the address was refused. */
  setStore(address: string): { saved: string } | { refused: string };
  shortcuts(): ShortcutEntryView[];
  /** Returns why the key was refused, if it was. */
  bind(shortcut: ShortcutName, key: KeyInput): string | undefined;
  resetShortcuts(): void;
  openPacksFolder(): void;
  reloadPacks(): void;
  setAlwaysOnTop(onTop: boolean): void;
  setCheckUpdates(check: boolean): void;
  setToolbarOnHover(onHover: boolean): void;
  /** Looks for a newer version; returns what to tell the player. */
  checkForUpdates(): Promise<string>;
}

const IS_MAC = /Mac|iPhone|iPad/.test(navigator.userAgent);

/** The names of keys whose value is not what is written on them. */
const KEY_NAMES: Record<string, string> = {
  " ": "Space",
  escape: "Esc",
  arrowup: "↑",
  arrowdown: "↓",
  arrowleft: "←",
  arrowright: "→",
};

/** "Ctrl+Shift+Z", or "Cmd+Shift+Z" on macOS. */
export function keyText(key: KeyInput): string {
  const lower = key.key.toLowerCase();
  const name = KEY_NAMES[lower] ?? (lower.length === 1 ? lower.toUpperCase() : key.key);
  const parts = [
    ...(key.command ? [IS_MAC ? "Cmd" : "Ctrl"] : []),
    ...(key.alt ? [IS_MAC ? "Option" : "Alt"] : []),
    ...(key.shift ? ["Shift"] : []),
    name.charAt(0).toUpperCase() + name.slice(1),
  ];
  return parts.join("+");
}

/** One setting: its name and help at the left, its control at the right. */
function row(label: string, control: HTMLElement, help?: HTMLElement | string): HTMLElement {
  const line = element(
    "div",
    "flex flex-wrap items-center justify-between gap-x-6 gap-y-2 px-4 py-3",
  );
  const text = element("div", "flex min-w-48 flex-1 flex-col gap-0.5");
  text.append(element("span", "text-sm font-medium", label));
  if (help !== undefined) {
    text.append(typeof help === "string" ? element("span", "text-xs text-fg-subtle", help) : help);
  }
  // A fixed slot keeps every control on the right edge, the same width on every row.
  const slot = element("div", "flex w-64 max-w-full shrink-0 justify-end");
  slot.append(control);
  line.append(text, slot);
  return line;
}

/** A titled group of settings, one card with a line between rows. */
function group(title: string, ...rows: HTMLElement[]): HTMLElement {
  const box = card();
  box.classList.add("divide-y", "divide-white/[0.06]");
  box.append(...rows);
  return section(title, [], box);
}

function toggle(checked: boolean, onChange: (checked: boolean) => void): HTMLInputElement {
  return checkbox("", checked, onChange).input;
}

function generalSection(content: SettingsContent, actions: SettingsActions): HTMLElement {
  const language = select([{ value: "en", label: "English" }], "en");
  language.disabled = true;
  language.title = "Only English for now";
  const rows = [
    row("Language", language),
    row(
      "Show the toolbar on hover",
      toggle(content.toolbarOnHover, actions.setToolbarOnHover),
      "Off: only Esc shows the toolbar above the tracker.",
    ),
  ];
  if (content.alwaysOnTop !== null) {
    rows.push(
      row(
        "Always on top",
        toggle(content.alwaysOnTop, actions.setAlwaysOnTop),
        "Keeps the tracker above the game.",
      ),
    );
  }
  return group("General", ...rows);
}

function packsSection(content: SettingsContent, actions: SettingsActions): HTMLElement {
  const buttons = element("div", "flex gap-2");
  buttons.append(button("Reload packs", actions.reloadPacks, { size: "sm", icon: "⟳" }));
  if (content.packsFolder !== null) {
    buttons.append(button("Open folder", actions.openPacksFolder, { size: "sm" }));
  }
  const help =
    content.packsFolder === null
      ? undefined
      : element("code", "break-all text-xs text-fg-subtle", content.packsFolder);
  return group("Packs", storeRow(content, actions), row("Packs folder", buttons, help));
}

const STORE_HELP =
  "Leave empty for the official store. Paste a GitHub repository, such as a fork, to test its packs.";

/** The store field, and a way back to the official store. */
function storeRow(content: SettingsContent, actions: SettingsActions): HTMLElement {
  const address = textInput(content.store);
  address.placeholder = content.officialStore;
  address.classList.add("w-full");
  const help = element("span", "text-xs text-fg-subtle", STORE_HELP);
  const official = button("Use official", () => apply(""), { variant: "ghost", size: "sm" });
  const apply = (written: string): void => {
    const result = actions.setStore(written);
    const refused = "refused" in result ? result.refused : undefined;
    address.classList.toggle("ring-danger", refused !== undefined);
    help.classList.toggle("text-danger", refused !== undefined);
    help.textContent = refused === undefined ? STORE_HELP : `Not saved: ${refused}.`;
    if ("saved" in result) {
      // The engine turns a GitHub repository into the address of its store.
      address.value = result.saved;
    }
    official.hidden = address.value.trim() === "";
  };
  address.addEventListener("change", () => apply(address.value));
  official.hidden = content.store === "";
  const control = element("div", "flex w-full flex-col items-end gap-2");
  control.append(address, official);
  return row("Pack store", control, help);
}

function updatesSection(
  check: boolean,
  content: SettingsContent,
  actions: SettingsActions,
): HTMLElement {
  const result = element(
    "span",
    "text-xs text-fg-subtle",
    `You have BombTracker ${content.version}.`,
  );
  const now = button(
    "Check now",
    () => {
      now.disabled = true;
      result.textContent = "Checking…";
      actions
        .checkForUpdates()
        .then((text) => {
          result.textContent = text;
        })
        .finally(() => {
          now.disabled = false;
        });
    },
    { size: "sm" },
  );
  return group(
    "Updates",
    row("Check at startup", toggle(check, actions.setCheckUpdates)),
    row("Check for updates", now, result),
  );
}

const SERVER_HELP = "Leave empty for the official server; write ws:// or wss:// for your own.";

function onlineSection(content: SettingsContent, actions: SettingsActions): HTMLElement {
  const name = textInput(content.playerName);
  name.placeholder = "Shown to the others in a room";
  name.maxLength = 32;
  name.classList.add("sm:w-72");
  name.addEventListener("change", () => actions.setPlayerName(name.value));

  const server = textInput(content.server);
  server.placeholder = content.officialServer;
  server.classList.add("sm:w-72");
  const serverHelp = element("span", "text-xs text-fg-subtle", SERVER_HELP);
  server.addEventListener("change", () => {
    const refused = actions.setServer(server.value);
    server.classList.toggle("ring-danger", refused !== undefined);
    serverHelp.classList.toggle("text-danger", refused !== undefined);
    serverHelp.textContent = refused ? `Not saved: ${refused}.` : SERVER_HELP;
  });

  return group("Online", row("Name in rooms", name), row("Room server", server, serverHelp));
}

function shortcutsSection(actions: SettingsActions): HTMLElement {
  const list = card();
  list.classList.add("divide-y", "divide-white/[0.06]");
  const message = element("p", "text-sm text-danger");
  let stopCapture: (() => void) | null = null;

  const draw = (): void => {
    list.replaceChildren(
      ...actions.shortcuts().map((entry) => {
        const keys = element("div", "flex flex-wrap items-center gap-2");
        if (entry.keys.length === 0) {
          keys.append(element("span", "text-xs text-fg-subtle", "None"));
        }
        for (const key of entry.keys) {
          keys.append(
            element(
              "kbd",
              "rounded-md bg-white/[0.06] px-2 py-0.5 font-mono text-xs text-fg ring-1 ring-inset ring-white/10",
              keyText(key),
            ),
          );
        }
        const change = button("Change", () => capture(entry, change), {
          variant: "ghost",
          size: "sm",
        });
        keys.append(change);
        return row(entry.label, keys);
      }),
    );
  };

  // The next key pressed becomes the shortcut's key; a click cancels.
  const capture = (entry: ShortcutEntryView, target: HTMLButtonElement): void => {
    const wasCapturing = stopCapture !== null;
    stopCapture?.();
    if (wasCapturing) {
      return;
    }
    target.textContent = "Press a key…";
    target.classList.add("bg-spark/15", "text-spark");
    const onKey = (event: KeyboardEvent): void => {
      event.preventDefault();
      event.stopPropagation();
      if (["Control", "Shift", "Alt", "Meta", "AltGraph"].includes(event.key)) {
        return;
      }
      const refused = actions.bind(entry.shortcut, {
        key: event.key,
        command: event.ctrlKey || event.metaKey,
        shift: event.shiftKey,
        alt: event.altKey,
      });
      message.textContent = refused ? `Not changed: ${refused}.` : "";
      stopCapture?.();
    };
    stopCapture = () => {
      document.removeEventListener("keydown", onKey, true);
      stopCapture = null;
      draw();
    };
    document.addEventListener("keydown", onKey, true);
  };

  const reset = button(
    "Reset all",
    async () => {
      if (await confirmAction("Put every shortcut back to its standard keys?", "Reset all")) {
        stopCapture?.();
        actions.resetShortcuts();
        message.textContent = "";
        draw();
      }
    },
    { variant: "ghost", size: "sm" },
  );
  draw();
  return section("Shortcuts", [reset], list, message);
}

export function renderSettings(
  target: HTMLElement,
  content: SettingsContent,
  actions: SettingsActions,
): void {
  const header = screenHeader(
    brandTitle("Settings", actions.home),
    button("Back", actions.back, { variant: "ghost", icon: "←" }),
  );
  const sections = [
    generalSection(content, actions),
    onlineSection(content, actions),
    packsSection(content, actions),
    shortcutsSection(actions),
  ];
  if (content.checkUpdates !== null) {
    sections.push(updatesSection(content.checkUpdates, content, actions));
  }
  const page = screen(header, ...sections);
  page.lastElementChild?.classList.replace("max-w-5xl", "max-w-3xl");
  target.replaceChildren(page);
}
