// The toolbar above the layouts (docs/07-interface.md §3.3). Hidden by
// default: it shows when the pointer reaches the top of the window (unless the
// player turned that off in the settings), or with Escape. Its buttons send inputs; the engine decides what they do.
import type { InputEvent, RoomView, ViewTree } from "../engine/tracker_wasm.js";

/** What the toolbar asks the page to do beyond sending inputs. */
export interface ToolbarActions {
  send(input: InputEvent): void;
  /** Back to the home screen. */
  home(): void;
  /** Resets after asking the player. */
  reset(): void;
  /** Asks for a name, then keeps the arrangement as a preset. */
  savePreset(): void;
  /** Opens the "Create room" dialog, to share this tracker. */
  createRoom(): void;
  /** Opens the "Join room" dialog. */
  joinRoom(): void;
  /** Joins the room of this tracker again, after a refusal or a close. */
  rejoinRoom(): void;
  leaveRoom(): void;
  copyRoomLink(): void;
}

/** The colour and words of the room indicator (docs/07-interface.md §3.6). */
function roomIndicator(room: RoomView): { state: string; text: string } {
  switch (room.status) {
    case "connected":
      return { state: "online", text: `● ${room.participants.length}` };
    case "connecting":
      return { state: "waiting", text: "● Connecting…" };
    case "reconnecting":
      return { state: "waiting", text: "● Reconnecting…" };
    case "refused":
    case "closed":
      return { state: "offline", text: "● Offline" };
  }
}

/** A zoom in percent as the menu writes it: x1, x1.5, x2. */
function zoomLabel(percent: number): string {
  return `x${percent / 100}`;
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
  /** Updates the room indicator and menu. */
  updateRoom(room: RoomView | null | undefined): void;
  toggle(): void;
  hide(): void;
  /** Whether the pointer at the top of the window shows the toolbar. */
  setRevealOnHover(onHover: boolean): void;
}

export function createToolbar(element: HTMLElement, actions: ToolbarActions): Toolbar {
  let tree: ViewTree | null = null;
  const home = button("⌂", () => actions.home());
  const undo = button("Undo", () => actions.send({ type: "undo" }));
  const redo = button("Redo", () => actions.send({ type: "redo" }));
  const layouts = menu("Layouts");
  const presets = menu("Presets");
  const arrange = button("Arrange", () =>
    actions.send({ type: tree?.arranging ? "stopArranging" : "startArranging" }),
  );
  const zoom = menu("x1");
  zoom.root.classList.add("zoom-menu");
  const reset = button("Reset", () => actions.reset());
  const room = menu("Room");
  room.root.classList.add("room-menu");
  home.title = "Home (Ctrl+H)";
  home.setAttribute("aria-label", "Home");
  undo.title = "Undo (Ctrl+Z)";
  redo.title = "Redo (Ctrl+Shift+Z)";
  arrange.title = "Move and hide layouts (Ctrl+E)";
  reset.title = "Every item back to its start (Ctrl+Shift+R)";
  element.replaceChildren(
    home,
    undo,
    redo,
    layouts.root,
    arrange,
    presets.root,
    zoom.root,
    reset,
    room.root,
  );
  const roomSummary = room.root.querySelector("summary");
  const zoomSummary = zoom.root.querySelector("summary");
  if (zoomSummary !== null) {
    zoomSummary.title = "Zoom: draw the tracker bigger";
  }

  const show = (): void => element.classList.add("visible");
  const hide = (): void => {
    element.classList.remove("visible");
    for (const details of Array.from(element.querySelectorAll("details"))) {
      details.open = false;
    }
  };
  let revealOnHover = true;
  document.addEventListener("pointermove", (event) => {
    if (revealOnHover && event.clientY <= REVEAL_ZONE) {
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

      if (zoomSummary !== null) {
        zoomSummary.textContent = `🔍 ${zoomLabel(next.zoom)}`;
      }
      zoom.list.replaceChildren(
        ...next.zooms.map((percent) => {
          const choice = button(zoomLabel(percent), () => {
            zoom.root.open = false;
            actions.send({ type: "setZoom", percent });
          });
          choice.classList.toggle("pressed", percent === next.zoom);
          choice.setAttribute("aria-pressed", String(percent === next.zoom));
          return choice;
        }),
      );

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
    updateRoom(view: RoomView | null | undefined): void {
      if (roomSummary === null) {
        return;
      }
      const closeAnd = (action: () => void) => () => {
        room.root.open = false;
        action();
      };
      if (view === null || view === undefined) {
        roomSummary.textContent = "Room";
        roomSummary.removeAttribute("data-state");
        roomSummary.title = "Share this tracker with others";
        room.list.replaceChildren(
          button("Create room…", closeAnd(actions.createRoom)),
          button("Join room…", closeAnd(actions.joinRoom)),
        );
        return;
      }
      const indicator = roomIndicator(view);
      roomSummary.textContent = indicator.text;
      roomSummary.dataset.state = indicator.state;
      roomSummary.title = `${view.name}: ${view.participants.join(", ") || "nobody"}`;
      const heading = document.createElement("strong");
      heading.textContent = view.name;
      const people = view.participants.map((name) => {
        const line = document.createElement("span");
        line.textContent = name || "(no name)";
        return line;
      });
      const offline = view.status === "refused" || view.status === "closed";
      room.list.replaceChildren(
        heading,
        ...people,
        ...(offline ? [button("Join again…", closeAnd(actions.rejoinRoom))] : []),
        button("Copy room link", closeAnd(actions.copyRoomLink)),
        button("Leave room", closeAnd(actions.leaveRoom)),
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
    setRevealOnHover(onHover: boolean): void {
      revealOnHover = onHover;
    },
  };
}
