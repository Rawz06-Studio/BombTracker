// The settings screen (docs/07-interface.md §3.8). The engine checks and keeps
// every value; this file draws the fields and passes what the player types.
import type { KeyInput, ShortcutEntryView, ShortcutName } from "../engine/tracker_wasm.js";
import { brandTitle } from "./brand.js";

export interface SettingsContent {
  playerName: string;
  /** The server of the settings; empty for the official one. */
  server: string;
  /** The address used when the setting is empty. */
  officialServer: string;
  /** The folder where the player adds packs, where there is one. */
  packsFolder: string | null;
  /** Whether the window stays on top; null where the app has no window. */
  alwaysOnTop: boolean | null;
  /** Whether updates are looked for at start; null where the host has none. */
  checkUpdates: boolean | null;
  version: string;
}

export interface SettingsActions {
  back(): void;
  /** The logo: back to the home screen. */
  home(): void;
  setPlayerName(name: string): void;
  /** Returns why the address was refused, if it was. */
  setServer(address: string): string | undefined;
  shortcuts(): ShortcutEntryView[];
  /** Returns why the key was refused, if it was. */
  bind(shortcut: ShortcutName, key: KeyInput): string | undefined;
  resetShortcuts(): void;
  openPacksFolder(): void;
  reloadPacks(): void;
  setAlwaysOnTop(onTop: boolean): void;
  setCheckUpdates(check: boolean): void;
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

function field(label: string, input: HTMLElement, help?: HTMLElement): HTMLElement {
  const line = create("label", "settings-field");
  line.append(create("span", "settings-label", label), input);
  if (help !== undefined) {
    line.append(help);
  }
  return line;
}

function textInput(value: string, placeholder: string): HTMLInputElement {
  const input = create("input", "settings-input");
  input.type = "text";
  input.value = value;
  input.placeholder = placeholder;
  input.spellcheck = false;
  return input;
}

function generalSection(content: SettingsContent, actions: SettingsActions): HTMLElement {
  const language = create("select", "settings-input");
  language.append(create("option", "", "English"));
  language.disabled = true;
  language.title = "Only English for now";
  const section = create("section", "home-section");
  section.append(create("h2", "home-heading", "General"), field("Language", language));
  if (content.alwaysOnTop !== null) {
    const onTop = create("input", "");
    onTop.type = "checkbox";
    onTop.checked = content.alwaysOnTop;
    onTop.addEventListener("change", () => actions.setAlwaysOnTop(onTop.checked));
    const help = create("span", "settings-help", "Keeps the tracker above the game.");
    section.append(field("Always on top", onTop, help));
  }
  return section;
}

function packsSection(content: SettingsContent, actions: SettingsActions): HTMLElement {
  const buttons = create("div", "home-actions");
  const reload = create("button", "home-action", "⟳ Reload packs");
  reload.type = "button";
  reload.addEventListener("click", actions.reloadPacks);
  buttons.append(reload);
  const section = create("section", "home-section");
  section.append(create("h2", "home-heading", "Packs"));
  if (content.packsFolder !== null) {
    const open = create("button", "home-action", "Open packs folder");
    open.type = "button";
    open.addEventListener("click", actions.openPacksFolder);
    buttons.append(open);
    const path = create("code", "settings-path", content.packsFolder);
    section.append(field("Packs folder", path));
  }
  section.append(buttons);
  return section;
}

function updatesSection(
  check: boolean,
  content: SettingsContent,
  actions: SettingsActions,
): HTMLElement {
  const atStart = create("input", "");
  atStart.type = "checkbox";
  atStart.checked = check;
  atStart.addEventListener("change", () => actions.setCheckUpdates(atStart.checked));
  const result = create("p", "settings-help", `You have BombTracker ${content.version}.`);
  const now = create("button", "home-action", "Check for updates");
  now.type = "button";
  now.addEventListener("click", () => {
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
  });
  const buttons = create("div", "home-actions");
  buttons.append(now);
  const section = create("section", "home-section");
  section.append(
    create("h2", "home-heading", "Updates"),
    field("Check at startup", atStart),
    buttons,
    result,
  );
  return section;
}

function onlineSection(content: SettingsContent, actions: SettingsActions): HTMLElement {
  const name = textInput(content.playerName, "Shown to the others in a room");
  name.maxLength = 32;
  name.addEventListener("change", () => actions.setPlayerName(name.value));

  const server = textInput(content.server, content.officialServer);
  const serverHelp = create(
    "span",
    "settings-help",
    "Leave empty for the official server; write ws:// or wss:// for your own.",
  );
  server.addEventListener("change", () => {
    const refused = actions.setServer(server.value);
    server.classList.toggle("invalid", refused !== undefined);
    serverHelp.textContent = refused
      ? `Not saved: ${refused}.`
      : "Leave empty for the official server; write ws:// or wss:// for your own.";
  });

  const section = create("section", "home-section");
  section.append(
    create("h2", "home-heading", "Online"),
    field("Name in rooms", name),
    field("Room server", server, serverHelp),
  );
  return section;
}

function shortcutsSection(actions: SettingsActions): HTMLElement {
  const list = create("div", "settings-shortcuts");
  const message = create("p", "settings-help");
  let stopCapture: (() => void) | null = null;

  const draw = (): void => {
    list.replaceChildren(
      ...actions.shortcuts().map((entry) => {
        const line = create("div", "settings-shortcut");
        const keys = create(
          "span",
          "settings-keys",
          entry.keys.length > 0 ? entry.keys.map(keyText).join("  or  ") : "None",
        );
        const change = create("button", "home-action settings-change", "Change");
        change.type = "button";
        change.addEventListener("click", () => capture(entry, change));
        line.append(create("span", "settings-label", entry.label), keys, change);
        return line;
      }),
    );
  };

  // The next key pressed becomes the shortcut's key; a click cancels.
  const capture = (entry: ShortcutEntryView, button: HTMLButtonElement): void => {
    const wasCapturing = stopCapture !== null;
    stopCapture?.();
    if (wasCapturing) {
      return;
    }
    button.textContent = "Press a key…";
    button.classList.add("pressed");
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

  const reset = create("button", "home-action", "Reset all shortcuts");
  reset.type = "button";
  reset.addEventListener("click", () => {
    if (window.confirm("Put every shortcut back to its standard keys?")) {
      stopCapture?.();
      actions.resetShortcuts();
      message.textContent = "";
      draw();
    }
  });
  draw();

  const section = create("section", "home-section");
  section.append(create("h2", "home-heading", "Shortcuts"), list, message, reset);
  return section;
}

export function renderSettings(
  element: HTMLElement,
  content: SettingsContent,
  actions: SettingsActions,
): void {
  const back = create("button", "home-action", "← Back");
  back.type = "button";
  back.addEventListener("click", actions.back);
  const header = create("header", "home-header");
  header.append(brandTitle("Settings", actions.home), back);

  const body = create("div", "home-body settings-body");
  body.append(
    generalSection(content, actions),
    packsSection(content, actions),
    onlineSection(content, actions),
    shortcutsSection(actions),
  );
  if (content.checkUpdates !== null) {
    body.append(updatesSection(content.checkUpdates, content, actions));
  }
  element.replaceChildren(header, body);
}
