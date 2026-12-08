// Starts the engine, opens the packs and the home screen, and keeps the
// screen in sync with the engine. Every tracker rule lives in the engine;
// this file only wires the pieces.

import { isDialogWindow, runDialogWindow } from "./dialog-window.js";
import {
  askText,
  confirmAction,
  openRoomChoice,
  openRoomDialog,
  openUpdateDialog,
  tell,
  useNativeDialogs,
} from "./dialogs.js";
import initEngine, {
  type DiagnosticView,
  Engine,
  engineVersion,
  forgetSession,
  type InputEvent,
  type InstalledPacksInput,
  type JoinModeName,
  type RecentSessions,
  type RecentSessionView,
  rememberSession,
  type SettingsSave,
  type ShortcutName,
  type WindowPlaceView,
} from "./engine/tracker_wasm.js";
import type { Host, UpdateInfo, WindowControl } from "./host/host.js";
import { isDesktop, tauriHost } from "./host/tauri.js";
import { webHost } from "./host/web.js";
import {
  HOME,
  Navigation,
  type Place,
  placeAtAddress,
  screenPlace,
  trackerOf,
} from "./navigation.js";
import { openPopOut, popOutAddress, takePopOut } from "./pop-out.js";
import { listenToArranging } from "./renderer/arrange.js";
import { renderComposition } from "./renderer/composition.js";
import { showDiagnostics } from "./renderer/diagnostics.js";
import { listenToHintSheets, markSelection } from "./renderer/hint-sheet.js";
import { renderHome } from "./renderer/home.js";
import { listenToInputs } from "./renderer/inputs.js";
import { type PacksTab, renderPacks, type StoreContent } from "./renderer/packs.js";
import { render, trackerSize } from "./renderer/render.js";
import { type JoinRequest, type RoomDialog, refusalText } from "./renderer/room-dialog.js";
import { renderSettings } from "./renderer/settings.js";
import { createToolbar } from "./renderer/toolbar.js";
import {
  connectRoom,
  fetchOpenRooms,
  type RoomConnection,
  roomLink,
  roomServerUrl,
} from "./room.js";
import {
  downloadPack,
  filesInput,
  isUnofficialStore,
  OFFICIAL_STORE,
  storeBase,
  storeIndex,
  storeUrl,
} from "./store.js";

/** The pack loaded first: its first preset is what "New tracker" opens. The
 * app installs it from the store when it starts with no pack. */
const DEFAULT_PACK = "oot";

/** Waits this long after a file change, since editors write in several steps. */
const RELOAD_DELAY_MS = 150;

/** Waits this long after a change before saving the session. */
const SAVE_DELAY_MS = 400;

/** Where the web version kept the name shown in rooms before the settings. */
const OLD_PLAYER_NAME_KEY = "bombtracker.playerName";

/** Puts the desktop window where it was last, and above the others if asked. */
async function placeWindow(host: Host, settings: SettingsSave): Promise<void> {
  if (host.window === null) {
    return;
  }
  try {
    if (settings.window) {
      await host.window.moveTo(settings.window);
    }
    await host.window.setAlwaysOnTop(settings.alwaysOnTop ?? false);
  } catch (error: unknown) {
    console.error("Cannot place the window", error);
  }
}

/** A new key for a saved session: only letters, digits and dashes. */
function newSessionId(): string {
  const random = Math.floor(Math.random() * 36 ** 4).toString(36);
  return `s-${Date.now().toString(36)}-${random}`;
}

function element(selector: string): HTMLElement {
  const found = document.querySelector<HTMLElement>(selector);
  if (found === null) {
    throw new Error(`The page has no ${selector} element.`);
  }
  return found;
}

/** Resolves at the next frame, once the page has its new size. */
function nextFrame(): Promise<void> {
  return new Promise((resolve) => {
    window.requestAnimationFrame(() => resolve());
  });
}

async function start(): Promise<void> {
  await initEngine();
  const host: Host = isDesktop() ? tauriHost : webHost;
  useNativeDialogs(host.dialogs);
  const engine = new Engine();
  const tracker = element("#tracker");
  const panel = element("#diagnostics");
  const diagnosticsByPack = new Map<string, DiagnosticView[]>();

  const home = element("#home");
  const toolbarElement = element("#toolbar");

  // The session on screen is kept under this id; none while on the home screen.
  let sessionId: string | null = null;
  let recent: RecentSessions = await host.loadRecent();

  const saveNow = async (): Promise<void> => {
    const save = engine.saveSession();
    const title = engine.sessionTitle();
    if (sessionId === null || save === undefined || save === null || title === undefined) {
      return;
    }
    const id = sessionId;
    await host.saveSession(id, save);
    const remembered = rememberSession(recent, {
      id,
      title,
      room: engine.roomStatus().room?.name,
      savedAt: Date.now(),
      window: host.window === null ? undefined : await freeWindowPlace(host.window),
    });
    recent = { sessions: remembered.sessions };
    await host.saveRecent(recent);
    await Promise.all(remembered.forgotten.map((forgotten) => host.deleteSession(forgotten)));
  };

  let saveTimer: number | undefined;
  const saveSoon = (): void => {
    window.clearTimeout(saveTimer);
    saveTimer = window.setTimeout(() => {
      saveNow().catch((error: unknown) => console.error(error));
    }, SAVE_DELAY_MS);
  };

  const roomServer = (): string => roomServerUrl(engine.settingsSave().server);
  /** Where packs are downloaded from now. */
  const packStore = (): string => storeBase(engine.settingsSave().store);
  const saveSettings = (): void => {
    host.saveSettings(engine.settingsSave()).catch((error: unknown) => console.error(error));
  };
  const savedSettings = await host.loadSettings();
  if (savedSettings !== null) {
    engine.useSettings(savedSettings);
  } else {
    engine.setPlayerName(window.localStorage.getItem(OLD_PLAYER_NAME_KEY) ?? "");
  }
  await placeWindow(host, engine.settingsSave());

  let room: RoomConnection | null = null;
  let dialog: RoomDialog | null = null;
  // A session started behind the Join dialog, shown only once the room is
  // joined (docs/07-interface.md §3.1): no tracker behind the dialog.
  let waitingForRoom = false;
  // What the player last joined with, for the small window of Ctrl+L.
  let lastJoin: JoinRequest | null = null;

  // After every message of the room: redraw, and settle the dialog.
  const roomChanged = (): void => {
    const view = engine.roomStatus().room;
    if (waitingForRoom) {
      if (view?.status === "connected") {
        waitingForRoom = false;
        dialog?.close();
        dialog = null;
        sessionId = newSessionId();
        navigate(trackerOf(sessionId, view.name));
        saveSoon();
      } else if (view?.status === "refused") {
        dialog?.refused(refusalText(view.refusal));
        room?.leave();
        room = null;
      }
      return;
    }
    toolbar.updateRoom(view);
    redraw();
    saveSoon();
    if (dialog === null) {
      return;
    }
    if (view?.status === "connected") {
      // In a room, the address is the room's link (docs/07-interface.md §2).
      if (sessionId !== null) {
        navigation.replace(trackerOf(sessionId, view.name));
      }
      dialog.close();
      dialog = null;
    } else if (view?.status === "refused") {
      dialog.refused(refusalText(view.refusal));
      room?.leave();
      room = null;
    }
  };

  const join = (request: JoinRequest): void => {
    room?.leave();
    lastJoin = request;
    engine.setPlayerName(request.name);
    saveSettings();
    room = connectRoom(engine, request, roomServer(), roomChanged);
  };

  const openJoinDialog = (roomName: string, mode: JoinModeName): void => {
    dialog = openRoomDialog(
      { room: roomName, password: "", name: engine.settingsSave().playerName, mode },
      join,
    );
  };

  /** Ctrl+L in the browser: the tracker and its room move into a small
   * window; this tab goes back home (docs/07-interface.md §3.3). */
  const popOut = async (): Promise<void> => {
    if (host.window !== null || sessionId === null || tracker.hidden) {
      return;
    }
    const id = sessionId;
    // The small window comes back to the room, which exists by now.
    const inRoom: JoinRequest | null =
      room !== null && lastJoin !== null ? { ...lastJoin, mode: "rejoin" } : null;
    const size = trackerSize(tracker);
    const opened = openPopOut(id, inRoom, size.width, size.height);
    if (opened === null) {
      void tell("The browser blocked the small window: allow pop-ups for this site.");
      return;
    }
    window.clearTimeout(saveTimer);
    await saveNow();
    room?.leave();
    room = null;
    sessionId = null;
    opened.location.href = popOutAddress(id);
    goHome();
  };

  /** Starts a session with `open` behind the Join dialog, over the screen
   * shown now; the tracker appears once the room is joined. */
  const joinBeforeShowing = (open: () => void, roomName: string, mode: JoinModeName): void => {
    open();
    waitingForRoom = true;
    dialog = openRoomDialog(
      { room: roomName, password: "", name: engine.settingsSave().playerName, mode },
      join,
      () => {
        if (waitingForRoom) {
          waitingForRoom = false;
          room?.leave();
          room = null;
        }
        dialog = null;
      },
    );
  };

  /** Asks for a name, then keeps the preset file that `content` writes. */
  const savePreset = async (content: (name: string) => string | undefined): Promise<void> => {
    const name = await askText({
      title: "Save as preset",
      label: "Name of the preset",
      value: "My preset",
      okLabel: "Save",
    });
    const file = name ? content(name) : undefined;
    if (!name || !file) {
      return;
    }
    try {
      const place = await host.savePresetFile(name, file);
      await tell(`Preset saved in ${place}.`);
    } catch (error: unknown) {
      await tell(`The preset could not be saved: ${String(error)}`);
    }
  };

  /** Resets every item, once the player confirms. */
  const confirmReset = async (): Promise<void> => {
    if (await confirmAction("Reset every item to its start? You can undo it.", "Reset")) {
      send({ type: "reset" });
    }
  };

  const toolbar = createToolbar(toolbarElement, {
    send: (input) => send(input),
    home: () => goHome(),
    // From a tracker: share it in a new room, join another, or come back.
    createRoom: () => openJoinDialog("", "create"),
    joinRoom: () => openJoinDialog("", "join"),
    rejoinRoom: () => openJoinDialog(engine.roomStatus().room?.name ?? "", "rejoin"),
    leaveRoom: () => {
      room?.leave();
      room = null;
      if (sessionId !== null) {
        navigation.replace(trackerOf(sessionId, null));
      }
    },
    copyRoomLink: () => {
      const name = engine.roomStatus().room?.name;
      if (name) {
        const link = roomLink(name, roomServer());
        navigator.clipboard.writeText(link).catch(() =>
          askText({
            title: "Room link",
            label: "Copy it: the password is not in it",
            value: link,
            okLabel: "Close",
          }),
        );
      }
    },
    reset: () => void confirmReset(),
    savePreset: () => void savePreset((name) => engine.presetFile(name)),
  });
  toolbar.setRevealOnHover(engine.settingsSave().toolbarOnHover ?? true);

  const redraw = (): void => {
    const tree = engine.view().tree;
    if (tree === undefined || tree === null) {
      return;
    }
    document.documentElement.style.background = tree.background;
    render(tracker, tree, { assetUrl: (asset) => host.assetUrl(asset) });
    markSelection();
    toolbar.update(tree);
    fitWindow();
  };

  const send = (input: InputEvent): void => {
    engine.input(input);
    room?.flush();
    redraw();
    saveSoon();
  };

  const showAllDiagnostics = (): void => {
    const all = [...diagnosticsByPack.values()].flat();
    const failed = all.some((diagnostic) => diagnostic.severity === "error");
    showDiagnostics(panel, all, failed && engine.view().tree !== undefined);
  };

  /** Loads a pack; returns whether it loaded. */
  const load = async (packId: string): Promise<boolean> => {
    const result = engine.loadPack(packId, await host.readPackFiles(packId));
    diagnosticsByPack.set(packId, result.diagnostics);
    showAllDiagnostics();
    return result.ok;
  };

  listenToInputs(tracker, send);
  listenToHintSheets(tracker, {
    send: (input) => send(input),
    catalog: (game) => engine.hintCatalog(game).catalog ?? null,
  });
  listenToArranging(tracker, send);

  // On the desktop the window takes the size of the tracker, and follows it
  // when a layout, a font or the zoom changes it (docs/07-interface.md §5).
  // The other screens get back the window the player had there.
  let freePlace: WindowPlaceView | null = null;
  let fitted = { width: 0, height: 0 };
  // Where a reopened session had its tracker, used once the tracker has its size.
  let sessionPlace: WindowPlaceView | null = null;
  // One window change at a time, in the order asked.
  let windowQueue: Promise<void> = Promise.resolve();
  const queueWindow = (change: (control: WindowControl) => Promise<void>): void => {
    const control = host.window;
    if (control === null) {
      return;
    }
    windowQueue = windowQueue
      .then(() => change(control))
      .catch((error: unknown) => console.error("Cannot change the window", error));
  };
  const fitWindow = (): void => {
    if (tracker.hidden) {
      return;
    }
    const size = trackerSize(tracker);
    if (size.width === 0 || (size.width === fitted.width && size.height === fitted.height)) {
      return;
    }
    // Leaving the home screen, the tracker goes where its session was, else
    // where the player last put a tracker, else in the middle of the home
    // window. Later changes of size keep its top left corner.
    const fromHome = fitted.width === 0;
    fitted = size;
    const remembered = fromHome ? (engine.settingsSave().trackerWindow ?? null) : null;
    const place = sessionPlace ?? remembered;
    sessionPlace = null;
    queueWindow(async (control) => {
      await control.fitTo(size.width, size.height, fromHome && place === null);
      await showWholeTracker(control, size);
      if (place !== null) {
        const now = await control.place();
        await control.moveTo({ ...now, x: place.x, y: place.y });
      }
    });
  };
  new ResizeObserver(fitWindow).observe(tracker);
  /**
   * Some systems count part of the window frame in its size (the title bar
   * of macOS): the page then gets less than the tracker. The page measures
   * what it really got and asks for the missing pixels.
   */
  const showWholeTracker = async (
    control: WindowControl,
    size: { width: number; height: number },
  ): Promise<void> => {
    await nextFrame();
    await nextFrame();
    const missingWidth = Math.max(0, Math.ceil(size.width - window.innerWidth));
    const missingHeight = Math.max(0, Math.ceil(size.height - window.innerHeight));
    if (missingWidth > 0 || missingHeight > 0) {
      await control.fitTo(size.width + missingWidth, size.height + missingHeight, false);
    }
  };
  const holdWindow = (): void =>
    queueWindow(async (control) => {
      freePlace ??= await control.place();
    });
  const releaseWindow = (): void => {
    fitted = { width: 0, height: 0 };
    queueWindow(async (control) => {
      const place = freePlace;
      freePlace = null;
      await control.release();
      // The home window comes back where and as the player left it.
      if (place !== null) {
        await control.moveTo(place);
      }
    });
  };
  /** Where the window is, with the size of the free window, to open it again. */
  const freeWindowPlace = async (control: WindowControl): Promise<WindowPlaceView> => {
    const place = await control.place();
    return freePlace === null
      ? place
      : { ...place, width: freePlace.width, height: freePlace.height };
  };

  document.addEventListener("keydown", (event) => {
    if (event.target instanceof HTMLTextAreaElement || event.target instanceof HTMLInputElement) {
      return;
    }
    if (!home.hidden) {
      return;
    }
    const shortcut: ShortcutName | undefined | null = engine.shortcut({
      key: event.key,
      command: event.ctrlKey || event.metaKey,
      shift: event.shiftKey,
      alt: event.altKey,
    }).shortcut;
    if (shortcut === undefined || shortcut === null) {
      return;
    }
    event.preventDefault();
    switch (shortcut) {
      case "undo":
        send({ type: "undo" });
        return;
      case "redo":
        send({ type: "redo" });
        return;
      case "toggleArranging":
        send({ type: engine.view().tree?.arranging ? "stopArranging" : "startArranging" });
        return;
      case "reset":
        void confirmReset();
        return;
      case "home":
        goHome();
        return;
      case "joinRoom":
        if (onHome()) {
          joinBeforeShowing(() => engine.startDefault(), "", "join");
        } else {
          openJoinDialog("", "join");
        }
        return;
      case "popOut":
        popOut().catch((error: unknown) => console.error(error));
        return;
      case "escape":
        if (engine.view().tree?.arranging) {
          send({ type: "stopArranging" });
        } else {
          send({ type: "closePopup" });
          toolbar.toggle();
        }
        return;
    }
  });

  const onHome = (): boolean => !home.hidden;
  // "Join room" with a free composition: the room dialog opens once it starts.
  let joinAfterComposition = false;
  let availableUpdate: UpdateInfo | null = null;
  // Draws the screen shown in place of the tracker again, after a pack reload.
  let refreshScreen = (): void => {};

  const showTracker = (): void => {
    holdWindow();
    home.hidden = true;
    tracker.hidden = false;
    toolbarElement.hidden = false;
    redraw();
    toolbar.updateRoom(engine.roomStatus().room);
  };

  /** Hides the tracker for a screen drawn in its place. */
  const leaveTrackerView = (): void => {
    if (!tracker.hidden) {
      releaseWindow();
    }
    tracker.hidden = true;
    toolbarElement.hidden = true;
    toolbar.hide();
    home.hidden = false;
    document.documentElement.style.background = "";
  };

  const showHome = (): void => {
    refreshScreen = showHome;
    joinAfterComposition = false;
    leaveTrackerView();
    renderHome(
      home,
      {
        version: engineVersion(),
        update: availableUpdate?.version ?? null,
        recent: recent.sessions,
        presets: engine.presets().presets,
      },
      {
        openPreset: (id) => startSession(() => engine.startPreset(id)),
        openRecent: (session) => {
          openRecent(session).catch((error: unknown) => console.error(error));
        },
        forgetRecent: (id) => {
          recent = forgetSession(recent, id);
          Promise.all([host.saveRecent(recent), host.deleteSession(id)]).catch((error: unknown) =>
            console.error(error),
          );
          showHome();
        },
        newTracker: () => navigate(screenPlace("new")),
        home: () => showHome(),
        // A preset or a free composition first, then the room (docs/07-interface.md §3.1).
        joinRoom: () => joinBeforeShowing(() => engine.startDefault(), "", "join"),
        createRoom: () =>
          openRoomChoice(engine.presets().presets, (choice) => {
            if (choice === "composition") {
              joinAfterComposition = true;
              navigate(screenPlace("new"));
              return;
            }
            joinBeforeShowing(() => engine.startPreset(choice.preset), "", "create");
          }),
        loadOpenRooms: () => fetchOpenRooms(engine, roomServer()),
        // A room already shared reopens its session; otherwise the Join
        // dialog comes first, over the home screen.
        openRoom: (name) => {
          const known = recent.sessions.find((session) => session.room === name);
          if (known !== undefined) {
            navigate(trackerOf(known.id, name));
          } else {
            joinBeforeShowing(() => engine.startDefault(), name, "join");
          }
        },
        showUpdate: () => {
          if (availableUpdate !== null) {
            offerUpdate(availableUpdate);
          }
        },
        openSettings: () => navigate(screenPlace("settings")),
        openPacks: () => navigate(screenPlace("packs")),
        assetUrl: (asset) => host.assetUrl(asset),
      },
    );
  };

  /** The packs the player has, for the store's rules. */
  const installedPacks = (): InstalledPacksInput => ({
    packs: engine.packStatuses().packs.map((pack) => ({
      id: pack.folder,
      version: pack.version,
      source: sources.get(pack.folder) ?? "user",
    })),
  });

  let packsTab: PacksTab = "installed";
  let storeText: string | null = null;
  /** The store `storeText` came from: its packs are downloaded from there. */
  let storeTextBase: string = OFFICIAL_STORE;
  let storeContent: StoreContent = { state: "loading" };
  const storeBusy = new Set<string>();

  /** Downloads the store's list again, then shows it. */
  const refreshStore = async (): Promise<void> => {
    storeContent = { state: "loading" };
    await showPacks();
    try {
      storeTextBase = packStore();
      storeText = await storeIndex(storeTextBase);
      const view = engine.storeView(storeText, installedPacks());
      storeContent =
        view.error === undefined || view.error === null
          ? { state: "ready", cards: view.packs, busy: storeBusy }
          : { state: "failed", message: view.error };
    } catch (error: unknown) {
      console.error(error);
      storeContent = {
        state: "failed",
        message: `The store cannot be reached (${String(error)}). Check the connection, then refresh.`,
      };
    }
    await showPacks();
  };

  /** The cards again, after a pack was installed or uninstalled. */
  const redrawStore = (): void => {
    if (storeText !== null) {
      const view = engine.storeView(storeText, installedPacks());
      storeContent = { state: "ready", cards: view.packs, busy: storeBusy };
    }
  };

  /** Installs `id` and the packs it needs, each checked before it is kept. */
  const installFromStore = async (id: string): Promise<void> => {
    if (storeText === null) {
      return;
    }
    const plan = engine.storePlan(storeText, id, installedPacks());
    if (plan.error) {
      await tell(plan.error);
      return;
    }
    storeBusy.add(id);
    refreshScreen();
    try {
      for (const pack of plan.packs) {
        const files = await downloadPack(storeTextBase, pack);
        const check = engine.checkPack(filesInput(files));
        if (!check.ok) {
          const shown = check.diagnostics.slice(0, 3).map((diagnostic) => diagnostic.fullText);
          await tell(`${pack.name} has errors and was not installed.\n\n${shown.join("\n\n")}`);
          return;
        }
        await host.installPack(pack.id, files);
        sources.set(pack.id, "user");
        await load(pack.id);
      }
    } catch (error: unknown) {
      await tell(`The pack could not be installed: ${String(error)}`);
    } finally {
      storeBusy.delete(id);
      redrawStore();
      refreshScreen();
    }
  };

  /**
   * The packs live in the store: with no pack at all, the app installs the
   * default one, so that it opens on a working tracker. Offline, the home
   * screen points to the store instead.
   */
  const installFirstPack = async (): Promise<void> => {
    try {
      storeTextBase = packStore();
      storeText = await storeIndex(storeTextBase);
    } catch (error: unknown) {
      console.error("Cannot reach the store for the first pack", error);
      return;
    }
    await installFromStore(DEFAULT_PACK);
  };

  const uninstallFromStore = async (id: string): Promise<void> => {
    const refusal = engine.uninstallRefusal(id, installedPacks());
    if (refusal) {
      await tell(refusal);
      return;
    }
    if (
      !(await confirmAction(`Uninstall ${id}? Trackers that use it will not open.`, "Uninstall"))
    ) {
      return;
    }
    try {
      await host.uninstallPack(id);
    } catch (error: unknown) {
      await tell(`The pack could not be uninstalled: ${String(error)}`);
      return;
    }
    // The engine cannot forget a loaded pack: the app starts again without it,
    // on the same screen.
    window.location.reload();
  };

  const showPacks = async (): Promise<void> => {
    refreshScreen = () => {
      showPacks().catch((error: unknown) => console.error(error));
    };
    renderPacks(
      home,
      {
        tab: packsTab,
        store: storeContent,
        unofficialStore: isUnofficialStore(packStore()) ? packStore() : null,
        packs: engine.packStatuses().packs,
        sources,
        folder: await host.packsFolder(),
      },
      {
        back: () => navigation.back(),
        home: () => goHome(),
        reload: () => {
          loadAll()
            .then(() => showPacks())
            .catch((error: unknown) => console.error(error));
        },
        openFolder: () => {
          host
            .openPacksFolder()
            .catch((error: unknown) => tell(`Cannot open the folder: ${String(error)}`));
        },
        showTab: (tab) => {
          packsTab = tab;
          const work = tab === "store" ? refreshStore() : showPacks();
          work.catch((error: unknown) => console.error(error));
        },
        install: (id) => void installFromStore(id),
        uninstall: (id) => void uninstallFromStore(id),
        storeFile: (relative) => storeUrl(storeTextBase, relative),
        openSettings: () => navigate(screenPlace("settings")),
      },
    );
  };

  const showSettings = async (): Promise<void> => {
    refreshScreen = () => {};
    const saved = engine.settingsSave();
    renderSettings(
      home,
      {
        playerName: saved.playerName,
        server: saved.server ?? "",
        officialServer: roomServerUrl(null),
        store: saved.store ?? "",
        officialStore: storeBase(null),
        packsFolder: await host.packsFolder(),
        alwaysOnTop: host.window === null ? null : (saved.alwaysOnTop ?? false),
        checkUpdates: host.updates === null ? null : (saved.checkUpdates ?? true),
        toolbarOnHover: saved.toolbarOnHover ?? true,
        version: engineVersion(),
      },
      {
        back: () => navigation.back(),
        home: () => goHome(),
        setPlayerName: (name) => {
          engine.setPlayerName(name);
          saveSettings();
        },
        setServer: (address) => {
          const refused = engine.setServer(address) ?? undefined;
          saveSettings();
          return refused;
        },
        setStore: (address) => {
          const refused = engine.setStore(address) ?? undefined;
          saveSettings();
          // The list of the previous store is not this one's.
          storeText = null;
          storeContent = { state: "loading" };
          return refused === undefined ? { saved: engine.settingsSave().store ?? "" } : { refused };
        },
        shortcuts: () => engine.shortcutList().shortcuts,
        bind: (shortcut, key) => {
          const refused = engine.bindShortcut({ shortcut, key }) ?? undefined;
          saveSettings();
          return refused;
        },
        resetShortcuts: () => {
          engine.resetShortcuts();
          saveSettings();
        },
        openPacksFolder: () => {
          host
            .openPacksFolder()
            .catch((error: unknown) => tell(`Cannot open the folder: ${String(error)}`));
        },
        reloadPacks: () => {
          loadAll().catch((error: unknown) => console.error(error));
        },
        setCheckUpdates: (check) => {
          engine.setCheckUpdates(check);
          saveSettings();
        },
        setToolbarOnHover: (onHover) => {
          engine.setToolbarOnHover(onHover);
          saveSettings();
          toolbar.setRevealOnHover(onHover);
        },
        checkForUpdates: async () => {
          if (host.updates === null) {
            return "This version updates itself.";
          }
          try {
            const update = await host.updates.check();
            if (update === null) {
              return `You have the latest version (${engineVersion()}).`;
            }
            offerUpdate(update);
            return `BombTracker ${update.version} is available.`;
          } catch (error: unknown) {
            return `Cannot check for updates: ${String(error)}`;
          }
        },
        setAlwaysOnTop: (onTop) => {
          engine.setAlwaysOnTop(onTop);
          saveSettings();
          host.window?.setAlwaysOnTop(onTop).catch((error: unknown) => console.error(error));
        },
      },
    );
  };

  const showComposition = (): void => {
    // The choices in progress stay as they are.
    refreshScreen = () => {};
    renderComposition(
      home,
      { presets: engine.presets().presets, packs: engine.layoutChoices().packs },
      {
        back: () => navigation.back(),
        home: () => goHome(),
        start: (choice) => {
          const compose = (): void => engine.startComposition(choice.preset, choice.layouts);
          if (joinAfterComposition) {
            joinAfterComposition = false;
            joinBeforeShowing(compose, "", "create");
          } else {
            startSession(compose);
          }
        },
        saveAsPreset: (choice) =>
          void savePreset((name) => engine.chosenPresetFile(name, choice.preset, choice.layouts)),
      },
    );
  };

  /** Shows the update window, and marks the version on the home screen. */
  const offerUpdate = (update: UpdateInfo): void => {
    availableUpdate = update;
    if (onHome()) {
      refreshScreen();
    }
    openUpdateDialog(update, {
      install: async () => {
        await saveNow();
        await host.updates?.install();
      },
    });
  };

  /** Opens a new session; it is saved as soon as something changes. */
  const startSession = (open: () => void): void => {
    open();
    sessionId = newSessionId();
    navigate(trackerOf(sessionId, null));
    saveSoon();
  };

  const openRecent = async (session: RecentSessionView): Promise<void> => {
    // The tracker gives the window its size; the session only keeps its place,
    // put back once the tracker has its size.
    sessionPlace = session.window ?? null;
    await navigation.go(trackerOf(session.id, session.room ?? null));
  };

  /** Opens a saved session again; null when it is no longer saved. */
  const reopenSession = async (id: string): Promise<Place | null> => {
    const saved = await host.loadSession(id);
    if (saved === null) {
      recent = forgetSession(recent, id);
      await host.saveRecent(recent);
      return null;
    }
    engine.restoreSession(saved);
    sessionId = id;
    showTracker();
    // The small window of Ctrl+L joins the room of its tab, without asking.
    const handedOver = takePopOut(id);
    if (handedOver !== undefined) {
      if (handedOver !== null) {
        join(handedOver);
      }
      return trackerOf(id, handedOver?.room ?? null);
    }
    // A shared session goes back to its room, after the player confirms.
    const sharedRoom: string | null =
      recent.sessions.find((known) => known.id === id)?.room ?? null;
    if (sharedRoom !== null) {
      openJoinDialog(sharedRoom, "rejoin");
    }
    return trackerOf(id, sharedRoom);
  };

  /**
   * Opens the link of a room: the session already shared in it if there is
   * one, else the Join room dialog over the home screen, the tracker coming
   * once the room is joined (§3.1, §3.6). Returns null in that case.
   */
  const openRoomLink = async (roomName: string): Promise<Place | null> => {
    const known = recent.sessions.find((session) => session.room === roomName);
    const reopened = known === undefined ? null : await reopenSession(known.id);
    if (reopened !== null) {
      return reopened;
    }
    joinBeforeShowing(() => engine.startDefault(), roomName, "join");
    return null;
  };

  // The window remembers where it is, for the next launch and for the
  // session on screen (docs/07-interface.md §5).
  let windowTimer: number | undefined;
  host.window?.onChange(() => {
    window.clearTimeout(windowTimer);
    windowTimer = window.setTimeout(() => {
      if (host.window === null) {
        return;
      }
      // The home screen and the tracker each remember where the player put
      // them. The size to open a session with is the one of the free window.
      const onTracker = !tracker.hidden;
      host.window
        .place()
        .then((place) => {
          if (onTracker) {
            engine.setTrackerWindowPlace(place);
          } else {
            engine.setWindowPlace(place);
          }
          saveSettings();
          if (sessionId !== null) {
            saveSoon();
          }
        })
        .catch((error: unknown) => console.error(error));
    }, SAVE_DELAY_MS);
  });

  /**
   * Ends the session on screen before another screen, leaving the room after
   * the player confirms. Returns false when the player stays.
   */
  const leaveTracker = async (): Promise<boolean> => {
    if (
      room !== null &&
      !(await confirmAction("Leave the room and go back to the home screen?", "Leave"))
    ) {
      return false;
    }
    room?.leave();
    room = null;
    window.clearTimeout(saveTimer);
    try {
      await saveNow();
    } catch (error: unknown) {
      console.error(error);
    }
    sessionId = null;
    return true;
  };

  /** Opens the tracker of a place: its saved session, or a room link. */
  const openTracker = async (place: Place): Promise<Place | null> => {
    if (place.session !== null) {
      return reopenSession(place.session);
    }
    if (place.room !== null) {
      return openRoomLink(place.room);
    }
    return null;
  };

  /** Draws a place for the addresses and the history (docs/07-interface.md §2). */
  const showPlace = async (place: Place): Promise<Place | null> => {
    if (place.screen === "tracker" && place.session !== null && place.session === sessionId) {
      showTracker();
      return place;
    }
    const onTracker = !tracker.hidden;
    if (onTracker && sessionId !== null && !(await leaveTracker())) {
      return null;
    }
    switch (place.screen) {
      case "tracker": {
        const opened = await openTracker(place);
        if (opened === null) {
          showHome();
          return HOME;
        }
        return opened;
      }
      case "home":
        showHome();
        break;
      case "new":
        leaveTrackerView();
        showComposition();
        break;
      case "settings":
        leaveTrackerView();
        await showSettings();
        break;
      case "packs":
        leaveTrackerView();
        await showPacks();
        break;
    }
    return place;
  };
  const navigation = new Navigation(showPlace);
  const navigate = (place: Place): void => {
    navigation.go(place).catch((error: unknown) => console.error(error));
  };
  /** The Home button and shortcut. */
  const goHome = (): void => navigate(HOME);

  const sources = new Map<string, "official" | "user">();
  /** Reads every pack of the host, the default pack first: its first preset
   * is what "Join room" opens. Returns how many packs there are. */
  const loadAll = async (): Promise<number> => {
    const packs = await host.listPacks();
    const ordered = [...packs].sort((left, right) =>
      left.id === DEFAULT_PACK ? -1 : right.id === DEFAULT_PACK ? 1 : 0,
    );
    let waiting: string[] = [];
    for (const pack of ordered) {
      sources.set(pack.id, pack.source);
      if (!(await load(pack.id))) {
        waiting.push(pack.id);
      }
    }
    // A pack read before the packs it requires loads once they are there.
    while (waiting.length > 0) {
      const failed: string[] = [];
      for (const id of waiting) {
        if (!(await load(id))) {
          failed.push(id);
        }
      }
      if (failed.length === waiting.length) {
        break;
      }
      waiting = failed;
    }
    return packs.length;
  };
  if ((await loadAll()) === 0) {
    await installFirstPack();
  }
  // The app opens on the place of its address, home by default; a room link
  // opens a tracker and the dialog with the room's name (docs/07-interface.md
  // §2, §3.1, §3.6).
  await navigation.start(placeAtAddress());
  // The desktop app looks for a newer version when it starts (docs/06-architecture.md §9);
  // a failure, such as being offline, is only logged.
  if (host.updates !== null && (engine.settingsSave().checkUpdates ?? true)) {
    host.updates
      .check()
      .then((update) => {
        if (update !== null) {
          offerUpdate(update);
        }
      })
      .catch((error: unknown) => console.warn("Cannot check for updates", error));
  }

  const pending = new Map<string, number>();
  host.watchPacks((packId) => {
    window.clearTimeout(pending.get(packId));
    pending.set(
      packId,
      window.setTimeout(() => {
        load(packId)
          .then(() => {
            room?.flush();
            if (onHome()) {
              refreshScreen();
            } else {
              redraw();
            }
          })
          .catch((error: unknown) => console.error(error));
      }, RELOAD_DELAY_MS),
    );
  });
}

(isDialogWindow() ? runDialogWindow() : start()).catch((error: unknown) => {
  console.error(error);
});
