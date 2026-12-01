// The web host: reads packs from the server (docs/06-architecture.md §3).
// While developing, Vite tells it when a pack file changes.
import type { AssetRef, PackFilesInput, TextFile } from "../engine/tracker_wasm.js";
import type { Host, PackListing } from "./host.js";

/** One pack and its files, as /packs/index.json lists them. */
interface ServedPack extends PackListing {
  files: string[];
}

async function fetchText(url: string): Promise<string> {
  const response = await fetch(url, { cache: "no-store" });
  if (!response.ok) {
    throw new Error(`Cannot read ${url}: ${response.status} ${response.statusText}`);
  }
  return response.text();
}

async function servedPacks(): Promise<ServedPack[]> {
  return JSON.parse(await fetchText("/packs/index.json")) as ServedPack[];
}

export const webHost: Host = {
  listPacks: servedPacks,

  async readPackFiles(packId: string): Promise<PackFilesInput> {
    const pack = (await servedPacks()).find((served) => served.id === packId);
    if (pack === undefined) {
      throw new Error(`No pack called ${packId}.`);
    }
    const yamlFiles = pack.files.filter((file) => file.endsWith(".yaml"));
    const texts: TextFile[] = await Promise.all(
      yamlFiles.map(async (path) => ({
        path,
        content: await fetchText(`/packs/${pack.id}/${path}`),
      })),
    );
    return { paths: pack.files, texts };
  },

  assetUrl(asset: AssetRef): string {
    const path = asset.path.split("/").map(encodeURIComponent).join("/");
    return `/packs/${encodeURIComponent(asset.pack)}/${path}`;
  },

  watchPacks(changed: (packId: string) => void): void {
    import.meta.hot?.on("rawztracker:pack-changed", (data: { pack: string }) => {
      changed(data.pack);
    });
  },
};
