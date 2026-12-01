// Starts the engine, opens a pack and keeps the view in sync with the engine.
// Every tracker rule lives in the engine; this file only wires the pieces.
import initEngine, { Engine, type InputEvent } from "./engine/tracker_wasm.js";
import type { Host } from "./host/host.js";
import { isDesktop, tauriHost } from "./host/tauri.js";
import { webHost } from "./host/web.js";
import { showDiagnostics } from "./renderer/diagnostics.js";
import { listenToInputs } from "./renderer/inputs.js";
import { fitToWindow, render } from "./renderer/render.js";

/** The pack opened at start, until the composition screen exists (M3). */
const DEFAULT_PACK = "oot-standard";

/** Waits this long after a file change, since editors write in several steps. */
const RELOAD_DELAY_MS = 150;

function element(selector: string): HTMLElement {
  const found = document.querySelector<HTMLElement>(selector);
  if (found === null) {
    throw new Error(`The page has no ${selector} element.`);
  }
  return found;
}

async function start(): Promise<void> {
  await initEngine();
  const host: Host = isDesktop() ? tauriHost : webHost;
  const engine = new Engine();
  const tracker = element("#tracker");
  const panel = element("#diagnostics");

  const redraw = (): void => {
    const tree = engine.view().tree;
    if (tree !== undefined && tree !== null) {
      document.documentElement.style.background = tree.background;
      render(tracker, tree, { assetUrl: (asset) => host.assetUrl(asset) });
    }
  };

  const load = async (packId: string): Promise<void> => {
    const result = engine.loadPack(await host.readPackFiles(packId));
    const hasView = engine.view().tree !== undefined && engine.view().tree !== null;
    showDiagnostics(panel, result.diagnostics, hasView && !result.ok);
    if (result.layoutName) {
      document.title = `${result.layoutName} — RawZTracker`;
    }
    redraw();
  };

  new ResizeObserver(() => {
    const tree = engine.view().tree;
    if (tree !== undefined && tree !== null) {
      fitToWindow(tracker, tree.scaleToWindow);
    }
  }).observe(document.body);

  listenToInputs(tracker, (input: InputEvent) => {
    engine.input(input);
    redraw();
  });

  const packs = await host.listPacks();
  const pack = packs.find((listed) => listed.id === DEFAULT_PACK) ?? packs[0];
  if (pack === undefined) {
    showDiagnostics(panel, [], false, "No pack found.");
    return;
  }
  await load(pack.id);

  let pending: number | undefined;
  host.watchPacks((changedPack) => {
    if (changedPack !== pack.id) {
      return;
    }
    window.clearTimeout(pending);
    pending = window.setTimeout(() => {
      load(pack.id).catch((error: unknown) => console.error(error));
    }, RELOAD_DELAY_MS);
  });
}

start().catch((error: unknown) => {
  console.error(error);
});
