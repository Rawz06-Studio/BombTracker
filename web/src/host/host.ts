// What the engine needs from the platform it runs on (docs/06-architecture.md
// §3). The web and the desktop each provide one; the engine never knows which.
import type {
  AssetRef,
  PackFilesInput,
  RecentSessions,
  SessionSave,
  SettingsSave,
} from "../engine/tracker_wasm.js";

/** A pack the host can open. */
export interface PackListing {
  id: string;
}

export interface Host {
  /** The packs the player can open. */
  listPacks(): Promise<PackListing[]>;
  /** Every file name of a pack, with the content of its YAML files. */
  readPackFiles(packId: string): Promise<PackFilesInput>;
  /** The URL of a pack file, such as an item image. */
  assetUrl(asset: AssetRef): string;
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
