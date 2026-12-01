// The desktop host: reads packs from the disk through the Tauri app, which
// watches their folders (docs/06-architecture.md §3 and §5).
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { AssetRef, PackFilesInput } from "../engine/tracker_wasm.js";
import type { Host, PackListing } from "./host.js";

/** A pack folder on the disk, as the `list_packs` command returns it. */
interface DiskPack extends PackListing {
  root: string;
  source: "official" | "user";
}

const roots = new Map<string, string>();

export const tauriHost: Host = {
  async listPacks(): Promise<PackListing[]> {
    const packs = await invoke<DiskPack[]>("list_packs");
    roots.clear();
    for (const pack of packs) {
      roots.set(pack.id, pack.root);
    }
    return packs;
  },

  readPackFiles(packId: string): Promise<PackFilesInput> {
    return invoke<PackFilesInput>("read_pack", { id: packId });
  },

  assetUrl(asset: AssetRef): string {
    const root = roots.get(asset.pack);
    if (root === undefined) {
      return "";
    }
    return convertFileSrc(`${root}/${asset.path}`);
  },

  watchPacks(changed: (packId: string) => void): void {
    listen<string>("packs-changed", (event) => {
      changed(event.payload);
    }).catch((error: unknown) => {
      console.error("Cannot watch the packs", error);
    });
  },
};

/** Whether the page runs inside the desktop app. */
export function isDesktop(): boolean {
  return "__TAURI_INTERNALS__" in window;
}
