// The toolbar above the layouts (docs/07-interface.md §3.3). Hidden by
// default: it shows when the pointer reaches the top of the window, or with
// Escape. Its buttons send inputs; the engine decides what they do.
import type { InputEvent, ViewTree } from "../engine/tracker_wasm.js";

/** What the toolbar asks the page to do beyond sending inputs. */
export interface ToolbarActions {
  send(input: InputEvent): void;
  /** Resets after asking the player. */
  reset(): void;
  /** Asks for a name, then keeps the arrangement as a preset. */
  savePreset(): void;
}

/** How close to the top edge the pointer brings the toolbar, in pixels. */
const REVEAL_ZONE = 6;

function button(label: string, onClick: () => void): HTMLButtonElement {
  const element = document.createElement("button");
  element.type = "button";
  element.textContent = label;
  element.addEventListener("click", onClick);
  return element;
}

function menu(label: string): { root: HTMLDetailsElement; list: HTMLDivElement } {
  const root = document.createElement("details");
  root.className = "toolbar-menu";
  const summary = document.createElement("summary");
  summary.textContent = label;
  const list = document.createElement("div");
  list.className = "toolbar-menu-list";
  root.append(summary, list);
  return { root, list };
}

export interface Toolbar {
  /** Updates the buttons and menus from the view tree. */
  update(tree: ViewTree): void;
  toggle(): void;
  hide(): void;
}

export function createToolbar(element: HTMLElement, actions: ToolbarActions): Toolbar {
  let tree: ViewTree | null = null;
  const undo = button("Undo", () => actions.send({ type: "undo" }));
  const redo = button("Redo", () => actions.send({ type: "redo" }));
  const layouts = menu("Layouts");
  const presets = menu("Presets");
  const arrange = button("Arrange", () =>
    actions.send({ type: tree?.arranging ? "stopArranging" : "startArranging" }),
  );
  const reset = button("Reset", () => actions.reset());
  undo.title = "Undo (Ctrl+Z)";
  redo.title = "Redo (Ctrl+Shift+Z)";
  arrange.title = "Move, resize and hide layouts (Ctrl+E)";
  reset.title = "Every item back to its start (Ctrl+Shift+R)";
  element.replaceChildren(undo, redo, layouts.root, arrange, presets.root, reset);

  const show = (): void => element.classList.add("visible");
  const hide = (): void => {
    element.classList.remove("visible");
    for (const details of Array.from(element.querySelectorAll("details"))) {
      details.open = false;
    }
  };
  document.addEventListener("pointermove", (event) => {
    if (event.clientY <= REVEAL_ZONE) {
      show();
    }
  });
  element.addEventListener("pointerleave", () => {
    if (!element.querySelector("details[open]")) {
      hide();
    }
  });

  return {
    update(next: ViewTree): void {
      tree = next;
      undo.disabled = !next.canUndo;
      redo.disabled = !next.canRedo;
      arrange.classList.toggle("pressed", next.arranging);
      arrange.setAttribute("aria-pressed", String(next.arranging));

      layouts.list.replaceChildren(
        ...next.layouts.map((layout) => {
          const label = document.createElement("label");
          const checkbox = document.createElement("input");
          checkbox.type = "checkbox";
          checkbox.checked = layout.inComposition && !layout.hidden;
          checkbox.addEventListener("change", () => {
            actions.send({
              type: checkbox.checked ? "showLayout" : "hideLayout",
              layout: layout.id,
            });
          });
          label.append(checkbox, ` ${layout.name}`);
          return label;
        }),
      );

      presets.list.replaceChildren(
        ...next.presets.map((preset) =>
          button(preset.name, () => {
            presets.root.open = false;
            actions.send({ type: "usePreset", preset: preset.id });
          }),
        ),
        button("Save as preset…", () => {
          presets.root.open = false;
          actions.savePreset();
        }),
      );
    },
    toggle(): void {
      if (element.classList.contains("visible")) {
        hide();
      } else {
        show();
      }
    },
    hide,
  };
}
