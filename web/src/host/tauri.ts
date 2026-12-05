// The desktop host: reads packs from the disk through the Tauri app, which
// watches their folders (docs/06-architecture.md §3 and §5).
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AssetRef,
  PackFilesInput,
  RecentSessions,
  SessionSave,
  SettingsSave,
  WindowPlaceView,
} from "../engine/tracker_wasm.js";
import type { Host, PackListing, UpdateControl, UpdateInfo, WindowControl } from "./host.js";

/** A pack folder on the disk, as the `list_packs` command returns it. */
interface DiskPack extends PackListing {
  root: string;
}

const tauriWindow: WindowControl = {
  place(): Promise<WindowPlaceView> {
    return invoke<WindowPlaceView>("window_place");
  },

  moveTo(place: WindowPlaceView): Promise<void> {
    return invoke("move_window", { place });
  },

  fitTo(width: number, height: number): Promise<void> {
    return invoke("fit_window", { width, height });
  },

  release(): Promise<void> {
    return invoke("release_window");
  },

  setAlwaysOnTop(onTop: boolean): Promise<void> {
    return invoke("set_always_on_top", { onTop });
  },

  onChange(changed: () => void): void {
    listen("window-changed", () => changed()).catch((error: unknown) => {
      console.error("Cannot follow the window", error);
    });
  },
};

const tauriUpdates: UpdateControl = {
  check(): Promise<UpdateInfo | null> {
    return invoke<UpdateInfo | null>("check_update");
  },

  install(): Promise<void> {
    return invoke("install_update");
  },
};

export const tauriHost: Host = {
  window: tauriWindow,
  updates: tauriUpdates,

  async listPacks(): Promise<PackListing[]> {
    return invoke<DiskPack[]>("list_packs");
  },

  packsFolder(): Promise<string | null> {
    return invoke<string>("packs_folder");
  },

  openPacksFolder(): Promise<void> {
    return invoke("open_packs_folder");
  },

  readPackFiles(packId: string): Promise<PackFilesInput> {
    return invoke<PackFilesInput>("read_pack", { id: packId });
  },

  assetUrl(asset: AssetRef): string {
    // Served by the app's `pack://` protocol, the same way on every system.
    return convertFileSrc(`${asset.pack}/${asset.path}`, "pack");
  },

  async loadSettings(): Promise<SettingsSave | null> {
    const saved = await invoke<string | null>("load_settings");
    return saved === null ? null : (JSON.parse(saved) as SettingsSave);
  },

  saveSettings(settings: SettingsSave): Promise<void> {
    return invoke("save_settings", { content: JSON.stringify(settings) });
  },

  async loadRecent(): Promise<RecentSessions> {
    const saved = await invoke<string | null>("load_recent");
    return saved === null ? { sessions: [] } : (JSON.parse(saved) as RecentSessions);
  },

  saveRecent(recent: RecentSessions): Promise<void> {
    return invoke("save_recent", { content: JSON.stringify(recent) });
  },

  async loadSession(id: string): Promise<SessionSave | null> {
    const saved = await invoke<string | null>("load_session", { id });
    return saved === null ? null : (JSON.parse(saved) as SessionSave);
  },

  saveSession(id: string, save: SessionSave): Promise<void> {
    return invoke("save_session", { id, content: JSON.stringify(save) });
  },

  deleteSession(id: string): Promise<void> {
    return invoke("delete_session", { id });
  },

  savePresetFile(name: string, content: string): Promise<string> {
    return invoke<string>("save_preset", { name, content });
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
