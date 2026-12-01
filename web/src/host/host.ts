// What the engine needs from the platform it runs on (docs/06-architecture.md
// §3). The web and the desktop each provide one; the engine never knows which.
import type { AssetRef, PackFilesInput } from "../engine/tracker_wasm.js";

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
}
