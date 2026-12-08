// Downloads from the pack store (docs/06-architecture.md §8). The store is a
// static site on GitHub Pages: its index, then the files of each pack
// version. What to download and whether it may be installed is the engine's.
import type { DownloadView, PackFilesInput, TextFile } from "./engine/tracker_wasm.js";
import type { PackFile } from "./host/installed-packs.js";

/** The official store. GitHub Pages keeps the case of the repository's name
 * in the address. */
export const OFFICIAL_STORE = "https://rawz06-studio.github.io/BombTracker-packs/";

/** Where packs are downloaded from: the store of the settings, else the
 * build's one (a test build may set `VITE_STORE_URL`), else the official one.
 * The engine has already checked the setting and made it end with `/`. */
export function storeBase(setting: string | null | undefined): string {
  if (setting) {
    return setting;
  }
  const configured = import.meta.env.VITE_STORE_URL as string | undefined;
  const base = configured && configured.trim() !== "" ? configured.trim() : OFFICIAL_STORE;
  return base.endsWith("/") ? base : `${base}/`;
}

/** Whether packs come from somewhere else than the official store. */
export function isUnofficialStore(base: string): boolean {
  return base !== OFFICIAL_STORE;
}

/** The URL of a file of the store at `base`, `relative` to its index. */
export function storeUrl(base: string, relative: string): string {
  const path = relative.split("/").map(encodeURIComponent).join("/");
  return new URL(path, base).toString();
}

async function fetched(base: string, relative: string): Promise<Response> {
  const response = await fetch(storeUrl(base, relative), { cache: "no-store" });
  if (!response.ok) {
    throw new Error(
      `The store did not send ${relative}: ${response.status} ${response.statusText}`,
    );
  }
  return response;
}

/** The text of `index.json`; the engine reads it. */
export async function storeIndex(base: string): Promise<string> {
  return (await fetched(base, "index.json")).text();
}

/** Every file of one pack of an install plan. */
export async function downloadPack(base: string, pack: DownloadView): Promise<PackFile[]> {
  return Promise.all(
    pack.files.map(async (path) => ({
      path,
      bytes: new Uint8Array(await (await fetched(base, `${pack.folder}${path}`)).arrayBuffer()),
    })),
  );
}

const decoder = new TextDecoder();

/** Downloaded files, as the engine reads them to check the pack. */
export function filesInput(files: PackFile[]): PackFilesInput {
  const texts: TextFile[] = files
    .filter((file) => file.path.endsWith(".yaml"))
    .map((file) => ({ path: file.path, content: decoder.decode(file.bytes) }));
  return { paths: files.map((file) => file.path), texts };
}
