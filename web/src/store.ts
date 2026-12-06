// Downloads from the pack store (docs/06-architecture.md §8). The store is a
// static site on GitHub Pages: its index, then the files of each pack
// version. What to download and whether it may be installed is the engine's.
import type { DownloadView, PackFilesInput, TextFile } from "./engine/tracker_wasm.js";
import type { PackFile } from "./host/installed-packs.js";

/** The official store; a build may point to a test registry instead. GitHub
 * Pages keeps the case of the repository's name in the address. */
const OFFICIAL_STORE = "https://rawz06-studio.github.io/BombTracker-packs/";

function storeBase(): string {
  const configured = import.meta.env.VITE_STORE_URL as string | undefined;
  const base = configured && configured.trim() !== "" ? configured.trim() : OFFICIAL_STORE;
  return base.endsWith("/") ? base : `${base}/`;
}

/** The URL of a file of the store, `relative` to its index. */
export function storeUrl(relative: string): string {
  const path = relative.split("/").map(encodeURIComponent).join("/");
  return new URL(path, storeBase()).toString();
}

async function fetched(relative: string): Promise<Response> {
  const response = await fetch(storeUrl(relative), { cache: "no-store" });
  if (!response.ok) {
    throw new Error(
      `The store did not send ${relative}: ${response.status} ${response.statusText}`,
    );
  }
  return response;
}

/** The text of `index.json`; the engine reads it. */
export async function storeIndex(): Promise<string> {
  return (await fetched("index.json")).text();
}

/** Every file of one pack of an install plan. */
export async function downloadPack(pack: DownloadView): Promise<PackFile[]> {
  return Promise.all(
    pack.files.map(async (path) => ({
      path,
      bytes: new Uint8Array(await (await fetched(`${pack.folder}${path}`)).arrayBuffer()),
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
