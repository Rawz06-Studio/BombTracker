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
   * cannot resize it then (docs/07-interface.md §5). */
  fitTo(width: number, height: number): Promise<void>;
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

export interface Host {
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
