// The mode that moves, resizes and hides layouts (docs/07-interface.md §3.4).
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

/** Listens to drags of panes and separators, only while arranging. */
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

  listenToSeparators(container, arranging, send);
}

/**
 * A press in the gap of a split drags the separator between its two closest
 * zones; the new shares are the sizes of the zones when the pointer is let go.
 */
function listenToSeparators(
  container: HTMLElement,
  arranging: () => boolean,
  send: (input: InputEvent) => void,
): void {
  container.addEventListener("pointerdown", (event) => {
    const split = event.target;
    if (
      !arranging() ||
      !(split instanceof HTMLElement) ||
      !split.classList.contains("node-split")
    ) {
      return;
    }
    const row = split.classList.contains("split-row");
    const zones = Array.from(split.children).filter(
      (child): child is HTMLElement => child instanceof HTMLElement,
    );
    const position = (rect: DOMRect): number => (row ? rect.right : rect.bottom);
    const pointer = row ? event.clientX : event.clientY;
    const before = zones.findIndex(
      (zone, index) =>
        index < zones.length - 1 &&
        position(zone.getBoundingClientRect()) <= pointer &&
        (zones[index + 1]?.getBoundingClientRect()[row ? "left" : "top"] ?? 0) >= pointer,
    );
    const first = zones[before];
    const second = zones[before + 1];
    if (first === undefined || second === undefined) {
      return;
    }
    event.preventDefault();
    split.setPointerCapture(event.pointerId);
    const size = (zone: HTMLElement): number =>
      row ? zone.getBoundingClientRect().width : zone.getBoundingClientRect().height;
    const sizes = zones.map(size);
    const pairTotal = (sizes[before] ?? 0) + (sizes[before + 1] ?? 0);
    const start = pointer;

    const move = (moveEvent: PointerEvent): void => {
      const delta = (row ? moveEvent.clientX : moveEvent.clientY) - start;
      const firstSize = Math.min(Math.max((sizes[before] ?? 0) + delta, 24), pairTotal - 24);
      first.style.flex = `${firstSize} 1 0`;
      second.style.flex = `${pairTotal - firstSize} 1 0`;
      for (const [index, zone] of zones.entries()) {
        if (index !== before && index !== before + 1) {
          zone.style.flex = `${sizes[index] ?? 1} 1 0`;
        }
      }
    };
    const end = (): void => {
      split.removeEventListener("pointermove", move);
      split.removeEventListener("pointerup", end);
      const shares = zones.map((zone) => Math.max(1, Math.round(size(zone))));
      send({ type: "resize", path: split.dataset.path ?? "", shares });
    };
    split.addEventListener("pointermove", move);
    split.addEventListener("pointerup", end);
  });
}
