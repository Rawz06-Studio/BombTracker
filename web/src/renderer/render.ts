// Draws the view tree computed by the engine (docs/06-architecture.md §4).
// It decides nothing: every size, color, image and action comes from the
// tree. Elements are matched by key, so a click only updates what changed.
import type {
  AssetRef,
  ItemView,
  FontFace as PackFont,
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
  container.classList.toggle("pixelated", tree.pixelated);
  container.style.setProperty("--tracker-background", tree.background);
  container.classList.toggle("reflow", !tree.scaleToWindow);
  const previous = container.firstElementChild;
  const element = renderNode(tree.root, previous instanceof HTMLElement ? previous : null, context);
  if (element !== previous) {
    container.replaceChildren(element);
  }
  fitToWindow(container, tree.scaleToWindow);
}

/**
 * `resize: scale`: draws the layout at its natural size, then scales it so
 * that it fills the window without changing its proportions.
 */
export function fitToWindow(container: HTMLElement, scaleToWindow: boolean): void {
  const root = container.firstElementChild;
  if (!(root instanceof HTMLElement)) {
    return;
  }
  root.style.transform = "";
  container.style.width = "";
  container.style.height = "";
  if (!scaleToWindow) {
    return;
  }
  const width = root.offsetWidth;
  const height = root.offsetHeight;
  const available = container.parentElement?.getBoundingClientRect();
  if (width === 0 || height === 0 || available === undefined) {
    return;
  }
  const scale = Math.min(available.width / width, available.height / height);
  root.style.transform = `scale(${scale})`;
  container.style.width = `${width * scale}px`;
  container.style.height = `${height * scale}px`;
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
    renderChildren(element, node.children, context);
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
      return true;
    case "item":
    case "text":
    case "spacer":
    case "image":
    case "link":
    case "note":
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
      style.gap = `${kind.gap}px`;
      return;
    case "column":
      element.className = "node-column";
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
  }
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

  const frame = childOfClass(element, "div", "item-frame");
  frame.style.opacity = String(item.opacity);
  frame.style.filter = item.grayscale ? "grayscale(1)" : "";
  applyImage(frame, item.image, item.size, item.name, context);

  const mark = childOfClass(element, "span", "item-mark");
  mark.textContent = item.mark ?? "";
  mark.hidden = item.mark === undefined || item.mark === null;
  applyLook(mark, item.markLook);

  const text = childOfClass(element, "span", "item-text");
  text.textContent = item.text ?? "";
  text.hidden = item.text === undefined || item.text === null;
  applyLook(text, item.textLook);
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
