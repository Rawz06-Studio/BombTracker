// Starts the engine and shows that it is loaded. The renderer arrives with M1.
import initEngine, { engineVersion } from "./engine/tracker_wasm.js";

async function start(): Promise<void> {
  await initEngine();
  const app: HTMLElement | null = document.querySelector("#app");
  if (app === null) {
    throw new Error("The page has no #app element.");
  }
  app.textContent = `RawZTracker — engine ${engineVersion()}`;
}

start().catch((error: unknown) => {
  console.error(error);
});
