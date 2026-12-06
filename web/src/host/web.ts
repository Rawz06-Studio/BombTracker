// The web host: reads packs from the server (docs/06-architecture.md §3).
// While developing, Vite tells it when a pack file changes.
import type {
  AssetRef,
  PackFilesInput,
  RecentSessions,
  SessionSave,
  SettingsSave,
  TextFile,
} from "../engine/tracker_wasm.js";
import type { Host, PackListing } from "./host.js";
import {
  forgetPack,
  type PackFile,
  storedPack,
  storedPacks,
  storePack,
} from "./installed-packs.js";

/** One pack and its files, as /packs/index.json lists them. */
interface ServedPack {
  id: string;
  files: string[];
}

async function fetchText(url: string): Promise<string> {
  const response = await fetch(url, { cache: "no-store" });
  if (!response.ok) {
    throw new Error(`Cannot read ${url}: ${response.status} ${response.statusText}`);
  }
  return response.text();
}

/** The keys of the recent sessions in the browser's storage. */
const RECENT_KEY = "bombtracker.recent";
const SETTINGS_KEY = "bombtracker.settings";
const SESSION_KEY_PREFIX = "bombtracker.session.";

/** The prefix of the keys before the app was renamed BombTracker. */
const OLD_KEY_PREFIX = "rawztracker.";
const KEY_PREFIX = "bombtracker.";

/**
 * Moves what the browser saved under the old name to the new one, so that
 * players keep their settings and sessions. A key already saved under the new
 * name wins. Runs once, when the module loads, before anything is read.
 */
function moveOldKeys(): void {
  const oldKeys: string[] = [];
  for (let index = 0; index < window.localStorage.length; index++) {
    const key = window.localStorage.key(index);
    if (key?.startsWith(OLD_KEY_PREFIX)) {
      oldKeys.push(key);
    }
  }
  for (const oldKey of oldKeys) {
    const newKey = KEY_PREFIX + oldKey.slice(OLD_KEY_PREFIX.length);
    const value = window.localStorage.getItem(oldKey);
    if (value !== null && window.localStorage.getItem(newKey) === null) {
      window.localStorage.setItem(newKey, value);
    }
    window.localStorage.removeItem(oldKey);
  }
}

moveOldKeys();

function readJson<T>(key: string): T | null {
  const saved = window.localStorage.getItem(key);
  return saved === null ? null : (JSON.parse(saved) as T);
}

async function servedPacks(): Promise<ServedPack[]> {
  return JSON.parse(await fetchText("/packs/index.json")) as ServedPack[];
}

/** The URLs of the files of installed packs, by `pack/path`; made when the
 * pack is read, since `assetUrl` must answer at once. */
const installedUrls = new Map<string, string>();

function forgetUrls(packId: string): void {
  for (const [key, url] of installedUrls) {
    if (key.startsWith(`${packId}/`)) {
      URL.revokeObjectURL(url);
      installedUrls.delete(key);
    }
  }
}

const decoder = new TextDecoder();

// A blob URL has no file name: without a type, the browser does not draw an SVG
// image. Bitmaps and fonts are recognised from their bytes.
const SVG_TYPE = "image/svg+xml";

function blobOf(file: PackFile): Blob {
  const bytes = file.bytes as BlobPart;
  return file.path.endsWith(".svg") ? new Blob([bytes], { type: SVG_TYPE }) : new Blob([bytes]);
}

/** An installed pack's files, in the shape the engine reads. */
function installedFiles(packId: string, files: PackFile[]): PackFilesInput {
  forgetUrls(packId);
  const texts: TextFile[] = [];
  for (const file of files) {
    if (file.path.endsWith(".yaml")) {
      texts.push({ path: file.path, content: decoder.decode(file.bytes) });
    } else {
      installedUrls.set(`${packId}/${file.path}`, URL.createObjectURL(blobOf(file)));
    }
  }
  return { paths: files.map((file) => file.path), texts };
}

export const webHost: Host = {
  dialogs: null,
  // The browser's window belongs to the player.
  window: null,
  // The server always serves the latest version.
  updates: null,

  async listPacks(): Promise<PackListing[]> {
    // The packs its server offers, and those installed from the store, which
    // replace a served pack of the same id.
    const installed = new Set((await storedPacks()).map((pack) => pack.id));
    const served: PackListing[] = (await servedPacks())
      .filter((pack) => !installed.has(pack.id))
      .map((pack) => ({ id: pack.id, source: "official" }));
    return [...served, ...[...installed].map((id): PackListing => ({ id, source: "user" }))];
  },

  async installPack(id: string, files: PackFile[]): Promise<void> {
    await storePack({ id, files });
  },

  async uninstallPack(id: string): Promise<void> {
    forgetUrls(id);
    await forgetPack(id);
  },

  async packsFolder(): Promise<string | null> {
    return null;
  },

  async openPacksFolder(): Promise<void> {
    throw new Error("The web version has no packs folder.");
  },

  async readPackFiles(packId: string): Promise<PackFilesInput> {
    const installed = await storedPack(packId);
    if (installed !== null) {
      return installedFiles(packId, installed.files);
    }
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
    const installed = installedUrls.get(`${asset.pack}/${asset.path}`);
    if (installed !== undefined) {
      return installed;
    }
    const path = asset.path.split("/").map(encodeURIComponent).join("/");
    return `/packs/${encodeURIComponent(asset.pack)}/${path}`;
  },

  watchPacks(changed: (packId: string) => void): void {
    import.meta.hot?.on("bombtracker:pack-changed", (data: { pack: string }) => {
      changed(data.pack);
    });
  },

  async loadSettings(): Promise<SettingsSave | null> {
    return readJson<SettingsSave>(SETTINGS_KEY);
  },

  async saveSettings(settings: SettingsSave): Promise<void> {
    window.localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  },

  async loadRecent(): Promise<RecentSessions> {
    return readJson<RecentSessions>(RECENT_KEY) ?? { sessions: [] };
  },

  async saveRecent(recent: RecentSessions): Promise<void> {
    window.localStorage.setItem(RECENT_KEY, JSON.stringify(recent));
  },

  async loadSession(id: string): Promise<SessionSave | null> {
    return readJson<SessionSave>(SESSION_KEY_PREFIX + id);
  },

  async saveSession(id: string, save: SessionSave): Promise<void> {
    window.localStorage.setItem(SESSION_KEY_PREFIX + id, JSON.stringify(save));
  },

  async deleteSession(id: string): Promise<void> {
    window.localStorage.removeItem(SESSION_KEY_PREFIX + id);
  },

  async savePresetFile(name: string, content: string): Promise<string> {
    const fileName = `${
      name
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-|-$/g, "") || "preset"
    }.yaml`;
    const link = document.createElement("a");
    link.href = URL.createObjectURL(new Blob([content], { type: "text/yaml" }));
    link.download = fileName;
    link.click();
    URL.revokeObjectURL(link.href);
    return `your downloads (${fileName})`;
  },
};
