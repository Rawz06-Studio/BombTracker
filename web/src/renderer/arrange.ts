// The mode that moves and hides layouts (docs/07-interface.md §3.4). Layouts
// keep their size, so there is no separator to drag.
// It reads where the pointer is and sends the result to the engine, which
// decides the new arrangement.
import type { EdgeName, InputEvent } from "../engine/tracker_wasm.js";

const LAYOUT_TYPE = "text/rawztracker-layout";
const EDGES: EdgeName[] = ["left", "right", "top", "bottom"];

/** The side of `rect` closest to the point. */
function closestEdge(rect: DOMRect, x: number, y: number): EdgeName {
  const distances: Record<EdgeName, number> = {
    left: x - rect.left,
    right: rect.right - x,
    top: y - rect.top,
    bottom: rect.bottom - y,
  };
  return EDGES.reduce((best, edge) => (distances[edge] < distances[best] ? edge : best));
}

function paneOf(target: EventTarget | null): HTMLElement | null {
  return target instanceof Element ? target.closest<HTMLElement>(".node-pane") : null;
}

function clearDropMarks(container: HTMLElement): void {
  for (const pane of Array.from(container.querySelectorAll(".node-pane"))) {
    pane.classList.remove(...EDGES.map((edge) => `drop-${edge}`));
  }
}

/** Listens to drags of panes, only while arranging. */
export function listenToArranging(container: HTMLElement, send: (input: InputEvent) => void): void {
  const arranging = (): boolean => container.classList.contains("arranging");

  container.addEventListener(
    "click",
    (event) => {
      const hide =
        event.target instanceof Element
          ? event.target.closest<HTMLElement>("[data-hide-layout]")
          : null;
      if (hide?.dataset.hideLayout !== undefined) {
        event.stopPropagation();
        send({ type: "hideLayout", layout: hide.dataset.hideLayout });
      }
    },
    true,
  );

  container.addEventListener("dragstart", (event) => {
    const pane = paneOf(event.target);
    if (!arranging() || pane?.dataset.layout === undefined || event.dataTransfer === null) {
      return;
    }
    event.dataTransfer.setData(LAYOUT_TYPE, pane.dataset.layout);
    event.dataTransfer.effectAllowed = "move";
  });

  container.addEventListener("dragover", (event) => {
    const pane = paneOf(event.target);
    if (!arranging() || pane === null || !event.dataTransfer?.types.includes(LAYOUT_TYPE)) {
      return;
    }
    event.preventDefault();
    clearDropMarks(container);
    pane.classList.add(
      `drop-${closestEdge(pane.getBoundingClientRect(), event.clientX, event.clientY)}`,
    );
  });

  container.addEventListener("dragleave", (event) => {
    if (event.relatedTarget === null || !container.contains(event.relatedTarget as Node)) {
      clearDropMarks(container);
    }
  });

  container.addEventListener("drop", (event) => {
    const pane = paneOf(event.target);
    const layout = event.dataTransfer?.getData(LAYOUT_TYPE);
    clearDropMarks(container);
    if (!arranging() || pane?.dataset.layout === undefined || !layout) {
      return;
    }
    event.preventDefault();
    const edge = closestEdge(pane.getBoundingClientRect(), event.clientX, event.clientY);
    send({ type: "moveLayout", layout, target: pane.dataset.layout, edge });
  });
}
