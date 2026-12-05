// The composition screen (docs/07-interface.md §3.2): start from a preset or
// from nothing, tick the layouts, then start. The engine builds the
// composition from these choices; this file only keeps what is ticked.
import type { PackLayoutsView, PresetView } from "../engine/tracker_wasm.js";
import { brandTitle } from "./brand.js";

export interface CompositionContent {
  presets: PresetView[];
  packs: PackLayoutsView[];
}

/** What the player chose: a preset to start from, and the ticked layouts. */
export interface CompositionChoice {
  preset: string | null;
  layouts: string[];
}

export interface CompositionActions {
  back(): void;
  /** The logo: back to the home screen. */
  home(): void;
  start(choice: CompositionChoice): void;
  saveAsPreset(choice: CompositionChoice): void;
}

function create<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  className: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  element.className = className;
  if (text !== undefined) {
    element.textContent = text;
  }
  return element;
}

function presetSelect(presets: PresetView[], selected: string | null): HTMLSelectElement {
  const select = create("select", "compose-preset");
  const none = create("option", "", "None");
  none.value = "";
  select.append(none);
  for (const preset of presets) {
    const option = create("option", "", `${preset.name} (${preset.packName})`);
    option.value = preset.id;
    option.selected = preset.id === selected;
    select.append(option);
  }
  return select;
}

export function renderComposition(
  element: HTMLElement,
  content: CompositionContent,
  actions: CompositionActions,
): void {
  let preset: string | null = content.presets[0]?.id ?? null;
  const ticked = new Set<string>(content.presets[0]?.layouts ?? []);
  // In the order of the screen, so that new layouts are added in that order.
  const allLayouts = content.packs.flatMap((pack) => pack.layouts.map((layout) => layout.id));
  const choice = (): CompositionChoice => ({
    preset,
    layouts: allLayouts.filter((id) => ticked.has(id)),
  });

  const back = create("button", "home-action compose-back", "← Back");
  back.type = "button";
  back.addEventListener("click", actions.back);
  const header = create("header", "home-header");
  header.append(brandTitle("New tracker", actions.home), back);

  const select = presetSelect(content.presets, preset);
  const presetLine = create("label", "compose-line", "Start from preset ");
  presetLine.append(select);

  const checkboxes = new Map<string, HTMLInputElement>();
  const packs = create("div", "compose-packs");
  for (const pack of content.packs) {
    const line = create("fieldset", "compose-pack");
    line.append(create("legend", "compose-pack-name", pack.packName));
    for (const layout of pack.layouts) {
      const label = create("label", "compose-layout");
      const checkbox = create("input", "");
      checkbox.type = "checkbox";
      checkbox.checked = ticked.has(layout.id);
      checkbox.addEventListener("change", () => {
        if (checkbox.checked) {
          ticked.add(layout.id);
        } else {
          ticked.delete(layout.id);
        }
        update();
      });
      checkboxes.set(layout.id, checkbox);
      label.append(checkbox, ` ${layout.name}`);
      line.append(label);
    }
    packs.append(line);
  }

  const save = create("button", "home-action", "Save as preset…");
  save.type = "button";
  save.addEventListener("click", () => actions.saveAsPreset(choice()));
  const start = create("button", "home-action compose-start", "Start ▸");
  start.type = "button";
  start.addEventListener("click", () => actions.start(choice()));
  const footer = create("div", "home-actions compose-actions");
  footer.append(save, start);

  const update = (): void => {
    const empty = ticked.size === 0;
    start.disabled = empty;
    save.disabled = empty;
  };

  select.addEventListener("change", () => {
    preset = select.value === "" ? null : select.value;
    const chosen = content.presets.find((candidate) => candidate.id === preset);
    if (chosen !== undefined) {
      ticked.clear();
      for (const id of chosen.layouts) {
        ticked.add(id);
      }
      for (const [id, checkbox] of checkboxes) {
        checkbox.checked = ticked.has(id);
      }
    }
    update();
  });
  update();

  const body = create("div", "home-body");
  body.append(presetLine, create("h2", "home-heading", "Layouts"), packs, footer);
  element.replaceChildren(header, body);
}
