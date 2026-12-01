// What the engine needs from the platform it runs on (docs/06-architecture.md
// §3). The web and the desktop each provide one; the engine never knows which.
import type { AssetRef, PackFilesInput, SessionSave } from "../engine/tracker_wasm.js";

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
  /** The last saved session, if any. */
  loadSession(): Promise<SessionSave | null>;
  saveSession(save: SessionSave): Promise<void>;
  /** Keeps a preset file; returns where it went, to tell the player. */
  savePresetFile(name: string, content: string): Promise<string>;
}
