// The desktop host: reads packs from the disk through the Tauri app, which
// watches their folders (docs/06-architecture.md §3 and §5).
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { emitTo, listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ask, message } from "@tauri-apps/plugin-dialog";
import type {
  AssetRef,
  PackFilesInput,
  RecentSessions,
  SessionSave,
  SettingsSave,
  WindowPlaceView,
} from "../engine/tracker_wasm.js";
import type {
  DialogKind,
  DialogReply,
  DialogWindow,
  DialogWindowEvents,
  Host,
  NativeDialogs,
  PackListing,
  UpdateControl,
  UpdateInfo,
  WindowControl,
} from "./host.js";
import type { PackFile } from "./installed-packs.js";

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

  fitTo(width: number, height: number, keepCenter: boolean): Promise<void> {
    return invoke("fit_window", { width, height, keepCenter });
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

/** The label of the dialog window, as the desktop app names it. */
const DIALOG_WINDOW = "dialog";
const MAIN_WINDOW = "main";

/** Events between the main window and the dialog window. */
const DIALOG_SUBMIT = "dialog-submit";
const DIALOG_REPLY = "dialog-reply";
const DIALOG_CLOSED = "dialog-closed";

/** Resolves when the dialog window open now is gone; null when none is. */
let dialogGone: Promise<void> | null = null;

async function openDialogWindow(
  kind: DialogKind,
  title: string,
  init: unknown,
  events: DialogWindowEvents,
): Promise<DialogWindow> {
  // One dialog window at a time: a new one replaces the one open now, once
  // that one has said it is gone, so that its events are not taken for ours.
  if (dialogGone !== null) {
    const previous = dialogGone;
    await invoke("close_dialog_window");
    await previous;
  }
  const unlisten: UnlistenFn[] = [];
  let markGone: () => void = () => {};
  dialogGone = new Promise((resolve) => {
    markGone = resolve;
  });
  unlisten.push(await listen(DIALOG_SUBMIT, (event) => events.submitted(event.payload)));
  unlisten.push(
    await listen(DIALOG_CLOSED, () => {
      for (const stop of unlisten) {
        stop();
      }
      dialogGone = null;
      markGone();
      events.closed();
    }),
  );
  await invoke("open_dialog_window", { kind, title, init: JSON.stringify(init) });
  return {
    reply(reply: DialogReply): void {
      emitTo(DIALOG_WINDOW, DIALOG_REPLY, reply).catch((error: unknown) => console.error(error));
    },
    close(): void {
      invoke("close_dialog_window").catch((error: unknown) => console.error(error));
    },
  };
}

const tauriDialogs: NativeDialogs = {
  ask(text: string, okLabel: string): Promise<boolean> {
    return ask(text, { title: "BombTracker", kind: "warning", okLabel, cancelLabel: "Cancel" });
  },

  async message(text: string): Promise<void> {
    await message(text, { title: "BombTracker", kind: "info" });
  },

  openWindow: openDialogWindow,
};

/** What a dialog window shows, as the desktop app keeps it for that window. */
export interface DialogRequest {
  kind: DialogKind;
  /** The dialog's starting values, in JSON. */
  init: string;
}

/** The side of the dialog window itself (docs/07-interface.md §5). */
export const dialogWindowSide = {
  /** Whether this page is the dialog window rather than the main one. */
  isDialogWindow(): boolean {
    return isDesktop() && getCurrentWindow().label === DIALOG_WINDOW;
  },

  request(): Promise<DialogRequest | null> {
    return invoke<DialogRequest | null>("dialog_request");
  },

  /** Gives the window the size of its content, then shows it. */
  show(width: number, height: number): Promise<void> {
    return invoke("show_dialog_window", { width, height });
  },

  submit(value: unknown): Promise<void> {
    return emitTo(MAIN_WINDOW, DIALOG_SUBMIT, value);
  },

  onReply(replied: (reply: DialogReply) => void): void {
    listen<DialogReply>(DIALOG_REPLY, (event) => replied(event.payload)).catch((error: unknown) =>
      console.error(error),
    );
  },

  close(): Promise<void> {
    return invoke("close_dialog_window");
  },
};

export const tauriHost: Host = {
  dialogs: tauriDialogs,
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

  async installPack(id: string, files: PackFile[]): Promise<void> {
    await invoke("begin_pack_install", { id });
    // One file at a time, as bytes: no JSON array of numbers for images.
    for (const file of files) {
      await invoke("write_pack_file", file.bytes, {
        headers: { pack: encodeURIComponent(id), path: encodeURIComponent(file.path) },
      });
    }
    await invoke("finish_pack_install", { id });
  },

  uninstallPack(id: string): Promise<void> {
    return invoke("uninstall_pack", { id });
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
