// Draws the view tree computed by the engine (docs/06-architecture.md §4).
// It decides nothing: every size, color and image comes from the tree.
// Elements are matched by key, so a click only updates what changed.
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
  const previous = container.firstElementChild;
  const element = renderNode(tree.root, previous instanceof HTMLElement ? previous : null, context);
  if (element !== previous) {
    container.replaceChildren(element);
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

function applyLook(element: HTMLElement, look: TextLook): void {
  element.style.color = look.color;
  element.style.fontSize = `${look.size}px`;
  element.style.fontFamily = look.family ? `"${look.family}", system-ui, sans-serif` : "";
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
  if (node.kind.type !== "item") {
    renderChildren(element, node.children, context);
  }
  return element;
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
      style.gridTemplateColumns = `repeat(${kind.columns}, max-content)`;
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
    case "item":
      applyItem(element, kind, context);
      return;
  }
}

function applyItem(element: HTMLElement, item: ItemView, context: RenderContext): void {
  element.className = "node-item";
  element.dataset.item = item.item;
  element.title = item.name;
  element.style.width = `${item.size}px`;
  element.style.height = `${item.size}px`;

  const frame = childOfClass(element, "div", "item-frame");
  frame.style.opacity = String(item.opacity);
  frame.style.filter = item.grayscale ? "grayscale(1)" : "";
  const image = childOfClass(frame, "img", "item-image");
  const source = context.assetUrl(item.image);
  if (image.getAttribute("src") !== source) {
    image.setAttribute("src", source);
  }
  image.alt = item.name;
  image.draggable = false;
  applyRegion(image, item);

  const mark = childOfClass(element, "span", "item-mark");
  mark.textContent = item.mark ?? "";
  mark.hidden = item.mark === undefined || item.mark === null;
  applyLook(mark, item.markLook);

  const text = childOfClass(element, "span", "item-text");
  text.textContent = item.text ?? "";
  text.hidden = item.text === undefined || item.text === null;
  applyLook(text, item.textLook);
}

/** Shows only the sheet cell of a sprite sheet image, scaled to the item. */
function applyRegion(image: HTMLImageElement, item: ItemView): void {
  const region = item.image.region;
  if (region === undefined || region === null) {
    image.classList.remove("item-image-cell");
    image.style.transform = "";
    return;
  }
  const scaleX = item.size / region.width;
  const scaleY = item.size / region.height;
  image.classList.add("item-image-cell");
  image.style.transform = `scale(${scaleX}, ${scaleY}) translate(${-region.x}px, ${-region.y}px)`;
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
