// The web host: reads packs from the server and turns pack files into URLs
// (docs/06-architecture.md §3). It holds no tracker rule.
import type { AssetRef, PackFilesInput, TextFile } from "../engine/tracker_wasm.js";

/** One pack and every file it holds, as /packs/index.json lists them. */
export interface PackListing {
  id: string;
  files: string[];
}

async function fetchText(url: string): Promise<string> {
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`Cannot read ${url}: ${response.status} ${response.statusText}`);
  }
  return response.text();
}

/** The packs the server offers. */
export async function listPacks(): Promise<PackListing[]> {
  const text = await fetchText("/packs/index.json");
  return JSON.parse(text) as PackListing[];
}

/** Every file name of a pack, with the content of its YAML files. */
export async function readPackFiles(pack: PackListing): Promise<PackFilesInput> {
  const yamlFiles = pack.files.filter((file) => file.endsWith(".yaml"));
  const texts: TextFile[] = await Promise.all(
    yamlFiles.map(async (path) => ({
      path,
      content: await fetchText(`/packs/${pack.id}/${path}`),
    })),
  );
  return { paths: pack.files, texts };
}

/** The URL of a pack file, such as an item image. */
export function assetUrl(asset: AssetRef): string {
  return `/packs/${encodeURIComponent(asset.pack)}/${asset.path.split("/").map(encodeURIComponent).join("/")}`;
}
