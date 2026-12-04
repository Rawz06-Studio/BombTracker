// Draws the view tree computed by the engine (docs/06-architecture.md §4).
// It decides nothing: every size, color, image and action comes from the
// tree. Elements are matched by key, so a click only updates what changed.
import type {
  AssetRef,
  ItemView,
  MarkView,
  FontFace as PackFont,
  PlaceView,
  TextLook,
  ViewKind,
  ViewNode,
  ViewTree,
} from "../engine/tracker_wasm.js";

/** What the renderer needs from the outside. */
export interface RenderContext {
  assetUrl(asset: AssetRef): string;
}

/** Draws `tree` inside `container`, reusing the elements already there. */
export function render(container: HTMLElement, tree: ViewTree, context: RenderContext): void {
  loadFonts(tree.fonts, context);
  container.classList.toggle("arranging", tree.arranging);
  const previous = container.firstElementChild;
  const element = renderNode(tree.root, previous instanceof HTMLElement ? previous : null, context);
  if (element !== previous) {
    container.replaceChildren(element);
  }
  fitPanes(container);
  // Pane headers and fonts change sizes after this frame: fit again.
  window.requestAnimationFrame(() => fitPanes(container));
}

/**
 * `resize: scale`: each layout is drawn at its natural size, then scaled so
 * that it fills its zone without changing its proportions.
 */
export function fitPanes(container: HTMLElement): void {
  for (const body of Array.from(container.querySelectorAll<HTMLElement>(".pane-body"))) {
    const content = body.firstElementChild;
    if (!(content instanceof HTMLElement)) {
      continue;
    }
    content.style.transform = "";
    if (body.dataset.scale !== "true") {
      continue;
    }
    const width = content.offsetWidth;
    const height = content.offsetHeight;
    const style = getComputedStyle(body);
    const availableWidth =
      body.clientWidth -
      Number.parseFloat(style.paddingLeft) -
      Number.parseFloat(style.paddingRight);
    const availableHeight =
      body.clientHeight -
      Number.parseFloat(style.paddingTop) -
      Number.parseFloat(style.paddingBottom);
    if (width === 0 || height === 0) {
      continue;
    }
    const scale = Math.min(availableWidth / width, availableHeight / height);
    content.style.transform = `scale(${scale})`;
  }
}

const loadedFonts = new Set<string>();

/** Registers each pack font once; texts using it redraw when it arrives. */
function loadFonts(fonts: PackFont[], context: RenderContext): void {
  for (const font of fonts) {
    if (loadedFonts.has(font.family)) {
      continue;
    }
    loadedFonts.add(font.family);
    const face = new FontFace(font.family, `url("${context.assetUrl(font.file)}")`);
    document.fonts.add(face);
    face.load().catch((error: unknown) => {
      console.error(`Cannot load the font ${font.file.path}`, error);
    });
  }
}

function renderNode(
  node: ViewNode,
  previous: HTMLElement | null,
  context: RenderContext,
): HTMLElement {
  const reusable = previous !== null && previous.dataset.type === node.kind.type;
  const element = reusable ? previous : document.createElement("div");
  element.dataset.key = node.key;
  element.dataset.type = node.kind.type;
  applyKind(element, node.kind, context);
  if (hasChildren(node.kind)) {
    // A pane keeps its header; its layout goes in its body.
    const host = node.kind.type === "pane" ? childOfClass(element, "div", "pane-body") : element;
    renderChildren(host, node.children, context);
    if (node.kind.type === "pane") {
      host.dataset.scale = String(node.kind.scaleToFit);
    }
  }
  if (node.kind.type === "split") {
    const shares = node.kind.shares;
    Array.from(element.children).forEach((child, index) => {
      if (child instanceof HTMLElement) {
        child.style.flex = `${shares[index] ?? 1} 1 0`;
      }
    });
  }
  return element;
}

/** Leaf nodes manage their own inner elements. */
function hasChildren(kind: ViewKind): boolean {
  switch (kind.type) {
    case "row":
    case "column":
    case "grid":
    case "popup":
    case "split":
    case "pane":
    case "board":
    case "slot":
      return true;
    case "item":
    case "text":
    case "spacer":
    case "image":
    case "link":
    case "note":
    case "empty":
    case "hints":
      return false;
  }
}

function renderChildren(element: HTMLElement, children: ViewNode[], context: RenderContext): void {
  const existing = new Map<string, HTMLElement>();
  for (const child of Array.from(element.children)) {
    if (child instanceof HTMLElement && child.dataset.key !== undefined) {
      existing.set(child.dataset.key, child);
    }
  }
  const rendered = children.map((child) =>
    renderNode(child, existing.get(child.key) ?? null, context),
  );
  const unchanged =
    rendered.length === element.children.length &&
    rendered.every((child, index) => element.children[index] === child);
  if (!unchanged) {
    element.replaceChildren(...rendered);
  }
}

function applyKind(element: HTMLElement, kind: ViewKind, context: RenderContext): void {
  const style = element.style;
  switch (kind.type) {
    case "row":
      element.className = "node-row";
      element.dataset.align = kind.align;
      style.gap = `${kind.gap}px`;
      return;
    case "column":
      element.className = "node-column";
      element.dataset.align = kind.align;
      style.gap = `${kind.gap}px`;
      return;
    case "grid":
      element.className = "node-grid";
      style.gap = `${kind.gap}px`;
      style.gridTemplateColumns =
        kind.columns === undefined || kind.columns === null
          ? `repeat(auto-fill, ${kind.itemSize}px)`
          : `repeat(${kind.columns}, max-content)`;
      return;
    case "text":
      element.className = "node-text";
      element.textContent = kind.text;
      applyLook(element, kind.look);
      return;
    case "spacer":
      element.className = "node-spacer";
      style.width = `${kind.size}px`;
      style.height = `${kind.size}px`;
      return;
    case "image":
      element.className = "node-image";
      style.width = `${kind.size}px`;
      style.height = `${kind.size}px`;
      applyImage(childOfClass(element, "div", "item-frame"), kind.image, kind.size, "", context);
      return;
    case "link": {
      element.className = "node-link";
      const anchor = childOfClass(element, "a", "link-anchor");
      anchor.href = kind.url;
      anchor.target = "_blank";
      anchor.rel = "noopener noreferrer";
      applyLook(anchor, kind.look);
      if (kind.image !== undefined && kind.image !== null) {
        anchor.textContent = "";
        anchor.style.width = `${kind.size}px`;
        anchor.style.height = `${kind.size}px`;
        applyImage(childOfClass(anchor, "div", "item-frame"), kind.image, kind.size, "", context);
      } else {
        anchor.textContent = kind.text ?? kind.url;
      }
      return;
    }
    case "note": {
      element.className = "node-note";
      const input = childOfClass(element, "textarea", "note-input");
      input.dataset.note = kind.note;
      input.rows = kind.lines;
      input.spellcheck = false;
      applyLook(input, kind.look);
      // Never overwrite what the player is typing.
      if (document.activeElement !== input && input.value !== kind.text) {
        input.value = kind.text;
      }
      return;
    }
    case "popup":
      element.className = "node-popup";
      element.dataset.open = String(kind.open);
      return;
    case "item":
      applyItem(element, kind, context);
      return;
    case "split":
      element.className = `node-split split-${kind.direction}`;
      element.dataset.path = kind.path;
      return;
    case "pane": {
      element.className = "node-pane";
      element.dataset.layout = kind.layout;
      element.style.background = kind.background;
      element.classList.toggle("pixelated", kind.pixelated);
      const header = childOfClass(element, "div", "pane-header");
      const handle = childOfClass(header, "span", "pane-handle");
      handle.textContent = kind.name;
      handle.draggable = true;
      handle.title = "Drag onto the side of another layout";
      const hide = childOfClass(header, "button", "pane-hide");
      hide.type = "button";
      hide.textContent = "Hide";
      hide.dataset.hideLayout = kind.layout;
      return;
    }
    case "board":
      // The background is the element's own, so that the slots stay its only children.
      element.className = "node-board";
      style.width = `${kind.width}px`;
      style.height = `${kind.height}px`;
      style.backgroundImage = `url("${context.assetUrl(kind.image)}")`;
      style.backgroundSize = `${kind.width}px ${kind.height}px`;
      return;
    case "slot":
      element.className = "node-slot";
      style.left = `${kind.x}px`;
      style.top = `${kind.y}px`;
      style.width = `${kind.width}px`;
      style.height = `${kind.height}px`;
      return;
    case "empty":
      element.className = "node-empty";
      element.textContent = kind.message;
      return;
    case "hints":
      applyHints(element, kind);
      return;
  }
}

/** The lines of a hint list; the editor reads them back from their data. */
function applyHints(element: HTMLElement, kind: Extract<ViewKind, { type: "hints" }>): void {
  element.className = "node-hints";
  element.dataset.hintList = kind.list;
  element.dataset.hintGame = kind.game;
  element.dataset.hintKinds = JSON.stringify(kind.kinds);
  const rows = kind.rows.map((row) => {
    const line = document.createElement("div");
    line.className = "hint-row";
    line.classList.toggle("hint-done", row.done);
    line.classList.toggle("hint-empty", row.kind === undefined || row.kind === null);
    line.dataset.hintRow = JSON.stringify(row);
    applyLook(line, kind.look);
    const summary = document.createElement("span");
    summary.className = "hint-summary";
    summary.textContent = row.summary || "—";
    line.append(summary);
    if (row.note !== "") {
      const note = document.createElement("span");
      note.className = "hint-note";
      note.textContent = row.note;
      line.append(note);
    }
    return line;
  });
  element.replaceChildren(...rows);
}

function applyLook(element: HTMLElement, look: TextLook): void {
  element.style.color = look.color;
  element.style.fontSize = `${look.size}px`;
  element.style.fontFamily = look.family ? `"${look.family}", system-ui, sans-serif` : "";
}

function applyItem(element: HTMLElement, item: ItemView, context: RenderContext): void {
  element.className = "node-item";
  element.dataset.item = item.item;
  element.dataset.leftClick = item.actions.leftClick;
  element.dataset.rightClick = item.actions.rightClick;
  element.dataset.middleClick = item.actions.middleClick;
  element.dataset.wheelUp = item.actions.wheelUp;
  element.dataset.wheelDown = item.actions.wheelDown;
  element.title = item.name;
  element.style.width = `${item.size}px`;
  element.style.height = `${item.size}px`;

  const glow = childOfClass(element, "img", "item-glow");
  element.classList.toggle("has-glow", item.glow !== undefined && item.glow !== null);
  glow.hidden = item.glow === undefined || item.glow === null;
  if (item.glow !== undefined && item.glow !== null) {
    const source = context.assetUrl(item.glow);
    if (glow.getAttribute("src") !== source) {
      glow.setAttribute("src", source);
    }
  }
  glow.alt = "";
  glow.draggable = false;

  const frame = childOfClass(element, "div", "item-frame");
  frame.style.opacity = String(item.opacity);
  frame.style.filter = item.grayscale ? "grayscale(1)" : "";
  applyImage(frame, item.image, item.size, item.name, context);

  const marks = childOfClass(element, "div", "item-marks");
  marks.replaceChildren(...item.marks.flatMap((mark) => markElements(mark, item.size, context)));

  const text = childOfClass(element, "span", "item-text");
  text.textContent = item.text ?? "";
  text.hidden = item.text === undefined || item.text === null;
  applyLook(text, item.textLook);
  applyPlace(text, item.textPlace);
}

/** The image and the label of one mark, each at the mark's place. */
function markElements(mark: MarkView, size: number, context: RenderContext): HTMLElement[] {
  const elements: HTMLElement[] = [];
  if (mark.image !== undefined && mark.image !== null) {
    const frame = document.createElement("div");
    frame.className = "item-mark-image";
    frame.style.translate = `${mark.place.x}px ${mark.place.y}px`;
    applyImage(frame, mark.image, size, "", context);
    elements.push(frame);
  }
  if (mark.label !== undefined && mark.label !== null) {
    const label = document.createElement("span");
    label.className = "item-mark";
    label.textContent = mark.label;
    applyLook(label, mark.look);
    applyPlace(label, mark.place);
    elements.push(label);
  }
  return elements;
}

/** Sticks `element` to a side, a corner or the center of the item, then moves it. */
function applyPlace(element: HTMLElement, place: PlaceView): void {
  const anchor = place.anchor;
  const left = anchor === "left" || anchor === "up-left" || anchor === "down-left";
  const right = anchor === "right" || anchor === "up-right" || anchor === "down-right";
  const up = anchor === "up" || anchor === "up-left" || anchor === "up-right";
  const down = anchor === "down" || anchor === "down-left" || anchor === "down-right";
  const style = element.style;
  style.left = left ? "0" : right ? "" : "50%";
  style.right = right ? "0" : "";
  style.top = up ? "0" : down ? "" : "50%";
  style.bottom = down ? "0" : "";
  const centerX = left || right ? "0px" : "-50%";
  const centerY = up || down ? "0px" : "-50%";
  style.translate = `calc(${centerX} + ${place.x}px) calc(${centerY} + ${place.y}px)`;
}

/** Shows an image, or only one cell of a sprite sheet, at `size`. */
function applyImage(
  frame: HTMLElement,
  asset: AssetRef,
  size: number,
  name: string,
  context: RenderContext,
): void {
  const image = childOfClass(frame, "img", "item-image");
  const source = context.assetUrl(asset);
  if (image.getAttribute("src") !== source) {
    image.setAttribute("src", source);
  }
  image.alt = name;
  image.draggable = false;
  const region = asset.region;
  if (region === undefined || region === null) {
    image.classList.remove("item-image-cell");
    image.style.transform = "";
    return;
  }
  image.classList.add("item-image-cell");
  image.style.transform = `scale(${size / region.width}, ${size / region.height}) translate(${-region.x}px, ${-region.y}px)`;
}

/** The child of `parent` with `className`, created once and kept. */
function childOfClass<K extends keyof HTMLElementTagNameMap>(
  parent: HTMLElement,
  tag: K,
  className: string,
): HTMLElementTagNameMap[K] {
  const found = parent.querySelector(`:scope > .${className}`);
  if (found instanceof HTMLElement && found.tagName.toLowerCase() === tag) {
    return found as HTMLElementTagNameMap[K];
  }
  const created = document.createElement(tag);
  created.className = className;
  parent.append(created);
  return created;
}
