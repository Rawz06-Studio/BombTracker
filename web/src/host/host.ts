// What the engine needs from the platform it runs on (docs/06-architecture.md
// §3). The web and the desktop each provide one; the engine never knows which.
import type {
  AssetRef,
  PackFilesInput,
  RecentSessions,
  SessionSave,
  SettingsSave,
  WindowPlaceView,
} from "../engine/tracker_wasm.js";
import type { PackFile } from "./installed-packs.js";

/** A pack the host can open. */
export interface PackListing {
  id: string;
  /** Shipped with the app, or added by the player. */
  source: "official" | "user";
}

/** The app's own window, on the desktop (docs/07-interface.md §5). */
export interface WindowControl {
  place(): Promise<WindowPlaceView>;
  /** Moves and resizes the window; a place out of every screen is not used. */
  moveTo(place: WindowPlaceView): Promise<void>;
  /** Gives the window the size of the tracker, in CSS pixels; the player
   * cannot resize it then (docs/07-interface.md §5). With `keepCenter`, the
   * window shrinks or grows around its middle. */
  fitTo(width: number, height: number, keepCenter: boolean): Promise<void>;
  /** Lets the player resize the window again, away from the tracker. */
  release(): Promise<void>;
  setAlwaysOnTop(onTop: boolean): Promise<void>;
  /** Calls `changed` each time the window moves or is resized. */
  onChange(changed: () => void): void;
}

/** A newer version of the app (docs/07-interface.md §3.11). */
export interface UpdateInfo {
  version: string;
  currentVersion: string;
  /** The release notes, in Markdown. */
  notes: string | null;
}

/** Updates of the app itself, on the desktop. */
export interface UpdateControl {
  /** The newer version, or null when the app is up to date. */
  check(): Promise<UpdateInfo | null>;
  /** Downloads and installs the newer version, then restarts the app. */
  install(): Promise<void>;
}

/** The dialogs that open in a window of their own on the desktop
 * (docs/07-interface.md §5); the web draws them in the page. */
export type DialogKind = "room" | "room-choice" | "update" | "text";

/** What the main window answers to the dialog window. */
export type DialogReply = { type: "refused"; message: string };

/** What happens in a dialog window, seen from the main window. */
export interface DialogWindowEvents {
  /** The player confirmed the dialog with this value. */
  submitted(value: unknown): void;
  /** The window is gone: confirmed, cancelled or closed by its title bar. */
  closed(): void;
}

/** A dialog window, seen from the main window. */
export interface DialogWindow {
  reply(reply: DialogReply): void;
  close(): void;
}

/** The system's own dialog boxes and windows. */
export interface NativeDialogs {
  /** A confirmation box; resolves with the player's answer. */
  ask(text: string, okLabel: string): Promise<boolean>;
  /** A message box; resolves once the player closes it. */
  message(text: string): Promise<void>;
  /** A modal window of the app over the main window, which waits for it. */
  openWindow(
    kind: DialogKind,
    title: string,
    init: unknown,
    events: DialogWindowEvents,
  ): Promise<DialogWindow>;
}

export interface Host {
  /** The system's dialogs, where the host has them. */
  dialogs: NativeDialogs | null;
  /** The app's updates, where the host installs them itself. */
  updates: UpdateControl | null;
  /** The window, where the host has one of its own. */
  window: WindowControl | null;
  /** The packs the player can open. */
  listPacks(): Promise<PackListing[]>;
  /** Every file name of a pack, with the content of its YAML files. */
  readPackFiles(packId: string): Promise<PackFilesInput>;
  /** The URL of a pack file, such as an item image. */
  assetUrl(asset: AssetRef): string;
  /** The folder where the player adds packs, where there is one. */
  packsFolder(): Promise<string | null>;
  /** Shows the packs folder in the file manager. */
  openPacksFolder(): Promise<void>;
  /** Installs a pack downloaded from the store, in place of the installed
   * one of the same id (docs/06-architecture.md §8). */
  installPack(id: string, files: PackFile[]): Promise<void>;
  /** Removes a pack the player added. */
  uninstallPack(id: string): Promise<void>;
  /** Calls `changed` with the pack id each time a file of a pack changes. */
  watchPacks(changed: (packId: string) => void): void;
  /** The player's settings, if they were ever saved. */
  loadSettings(): Promise<SettingsSave | null>;
  saveSettings(settings: SettingsSave): Promise<void>;
  /** The list of the home screen; the engine decides what is in it. */
  loadRecent(): Promise<RecentSessions>;
  saveRecent(recent: RecentSessions): Promise<void>;
  /** The session saved under `id`, if it is still there. */
  loadSession(id: string): Promise<SessionSave | null>;
  saveSession(id: string, save: SessionSave): Promise<void>;
  deleteSession(id: string): Promise<void>;
  /** Keeps a preset file; returns where it went, to tell the player. */
  savePresetFile(name: string, content: string): Promise<string>;
}
