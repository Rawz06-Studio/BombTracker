// Turns mouse events on items into raw inputs for the engine
// (docs/06-architecture.md §4.3). It does not decide what a click does.
import type { InputEvent } from "../engine/tracker_wasm.js";

function itemOf(target: EventTarget | null): string | null {
  if (!(target instanceof Element)) {
    return null;
  }
  const element = target.closest<HTMLElement>("[data-item]");
  return element?.dataset.item ?? null;
}

/** Listens to `container` and sends every input on an item to `send`. */
export function listenToInputs(container: HTMLElement, send: (input: InputEvent) => void): void {
  container.addEventListener("click", (event) => {
    const item = itemOf(event.target);
    if (item !== null) {
      send({ type: "pointer", item, button: "left" });
    }
  });
  container.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    const item = itemOf(event.target);
    if (item !== null) {
      send({ type: "pointer", item, button: "right" });
    }
  });
  container.addEventListener("mousedown", (event) => {
    // The middle button would start the browser's autoscroll.
    if (event.button === 1) {
      event.preventDefault();
    }
  });
  container.addEventListener("auxclick", (event) => {
    const item = itemOf(event.target);
    if (event.button === 1 && item !== null) {
      send({ type: "pointer", item, button: "middle" });
    }
  });
  container.addEventListener(
    "wheel",
    (event) => {
      const item = itemOf(event.target);
      if (item === null) {
        return;
      }
      event.preventDefault();
      send({ type: "wheel", item, direction: event.deltaY < 0 ? "up" : "down" });
    },
    { passive: false },
  );
}
