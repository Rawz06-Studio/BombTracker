// Starts the engine, opens the first official pack and keeps the view in
// sync with the engine. Every tracker rule lives in the engine.
import initEngine, {
  type DiagnosticView,
  Engine,
  type InputEvent,
  type LoadResult,
} from "./engine/tracker_wasm.js";
import { assetUrl, listPacks, readPackFiles } from "./host/web.js";
import { listenToInputs } from "./renderer/inputs.js";
import { render } from "./renderer/render.js";

function element(selector: string): HTMLElement {
  const found = document.querySelector<HTMLElement>(selector);
  if (found === null) {
    throw new Error(`The page has no ${selector} element.`);
  }
  return found;
}

function showDiagnostics(panel: HTMLElement, result: LoadResult): void {
  const lines = result.diagnostics.map(
    (diagnostic: DiagnosticView) =>
      `${diagnostic.severity}: ${diagnostic.message}\n  --> ${diagnostic.location}`,
  );
  panel.textContent = lines.join("\n");
  panel.hidden = lines.length === 0;
}

async function start(): Promise<void> {
  await initEngine();
  const engine = new Engine();
  const tracker = element("#tracker");
  const diagnostics = element("#diagnostics");

  const redraw = (): void => {
    const tree = engine.view().tree;
    if (tree !== undefined && tree !== null) {
      document.documentElement.style.background = tree.background;
      render(tracker, tree.root, { assetUrl });
    }
  };

  listenToInputs(tracker, (input: InputEvent) => {
    engine.input(input);
    redraw();
  });

  const [pack] = await listPacks();
  if (pack === undefined) {
    diagnostics.textContent = "No pack found.";
    diagnostics.hidden = false;
    return;
  }
  const result = engine.loadPack(await readPackFiles(pack));
  showDiagnostics(diagnostics, result);
  document.title = result.layoutName ? `${result.layoutName} — RawZTracker` : "RawZTracker";
  redraw();
}

start().catch((error: unknown) => {
  console.error(error);
});
