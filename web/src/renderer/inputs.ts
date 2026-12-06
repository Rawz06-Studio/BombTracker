// Sends the inputs of the player to the engine (docs/06-architecture.md §4.3).
// The view already says which action each input triggers on each item: this
// file only reads it back from the element, it decides nothing.
import type { ActionName, InputEvent } from "../engine/tracker_wasm.js";

type ActionSlot = "leftClick" | "rightClick" | "middleClick" | "wheelUp" | "wheelDown";

function itemInput(target: EventTarget | null, slot: ActionSlot): InputEvent | null {
  if (!(target instanceof Element)) {
    return null;
  }
  const element = target.closest<HTMLElement>("[data-item]");
  const item = element?.dataset.item;
  const action = element?.dataset[slot] as ActionName | undefined;
  if (item === undefined || action === undefined || action === "nothing") {
    return null;
  }
  return { type: "item", item, action };
}

/** Listens to `container` and sends every input to `send`. */
export function listenToInputs(container: HTMLElement, send: (input: InputEvent) => void): void {
  const sendIfAny = (input: InputEvent | null): void => {
    if (input !== null) {
      send(input);
    }
  };

  container.addEventListener("click", (event) => {
    const input = itemInput(event.target, "leftClick");
    const insidePopup =
      event.target instanceof Element && event.target.closest(".node-popup") !== null;
    if (input === null && !insidePopup && container.querySelector('[data-open="true"]')) {
      send({ type: "closePopup" });
      return;
    }
    sendIfAny(input);
  });
  container.addEventListener("contextmenu", (event) => {
    event.preventDefault();
    sendIfAny(itemInput(event.target, "rightClick"));
  });
  container.addEventListener("mousedown", (event) => {
    // The middle button would start the browser's autoscroll.
    if (event.button === 1) {
      event.preventDefault();
    }
  });
  container.addEventListener("auxclick", (event) => {
    if (event.button === 1) {
      sendIfAny(itemInput(event.target, "middleClick"));
    }
  });
  container.addEventListener(
    "wheel",
    (event) => {
      const input = itemInput(event.target, event.deltaY < 0 ? "wheelUp" : "wheelDown");
      if (input !== null) {
        event.preventDefault();
        send(input);
      }
    },
    { passive: false },
  );
  container.addEventListener("input", (event) => {
    const target = event.target;
    if (target instanceof HTMLTextAreaElement && target.dataset.note !== undefined) {
      send({ type: "note", note: target.dataset.note, text: target.value });
    }
  });
}
