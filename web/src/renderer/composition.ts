// The composition screen (docs/07-interface.md §3.2): start from a preset or
// from nothing, tick the layouts, then start. The engine builds the
// composition from these choices; this file only keeps what is ticked.
import type { PackLayoutsView, PresetView } from "../engine/tracker_wasm.js";
import {
  button,
  card,
  checkbox,
  element,
  field,
  screen,
  screenHeader,
  section,
  select,
} from "../ui/components.js";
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

export function renderComposition(
  target: HTMLElement,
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

  const header = screenHeader(
    brandTitle("New tracker", actions.home),
    button("Back", actions.back, { variant: "ghost", icon: "←" }),
  );

  const presetPicker = select(
    [
      { value: "", label: "None" },
      ...content.presets.map((one) => ({
        value: one.id,
        label: `${one.name} (${one.packName})`,
      })),
    ],
    preset ?? "",
  );
  const presetField = field(
    "Start from preset",
    presetPicker,
    "Choosing a preset ticks exactly its layouts.",
  );
  presetField.classList.add("max-w-md");

  const checkboxes = new Map<string, HTMLInputElement>();
  const packs = element("div", "grid grid-cols-[repeat(auto-fill,minmax(260px,1fr))] gap-3");
  for (const pack of content.packs) {
    const box = card();
    box.classList.add("flex", "flex-col", "gap-1", "p-3");
    box.append(element("h3", "px-3 pb-1 pt-1 text-sm font-semibold text-fg-muted", pack.packName));
    for (const layout of pack.layouts) {
      const { line, input } = checkbox(layout.name, ticked.has(layout.id), (checked) => {
        if (checked) {
          ticked.add(layout.id);
        } else {
          ticked.delete(layout.id);
        }
        update();
      });
      checkboxes.set(layout.id, input);
      box.append(line);
    }
    packs.append(box);
  }

  const save = button("Save as preset…", () => actions.saveAsPreset(choice()));
  const start = button("Start", () => actions.start(choice()), { variant: "primary", icon: "▸" });
  const footer = element("div", "flex flex-wrap justify-end gap-2");
  footer.append(save, start);

  const update = (): void => {
    const empty = ticked.size === 0;
    start.disabled = empty;
    save.disabled = empty;
  };

  presetPicker.addEventListener("change", () => {
    preset = presetPicker.value === "" ? null : presetPicker.value;
    const chosen = content.presets.find((candidate) => candidate.id === preset);
    if (chosen !== undefined) {
      ticked.clear();
      for (const id of chosen.layouts) {
        ticked.add(id);
      }
      for (const [id, box] of checkboxes) {
        box.checked = ticked.has(id);
      }
    }
    update();
  });
  update();

  target.replaceChildren(screen(header, presetField, section("Layouts", [], packs), footer));
}
