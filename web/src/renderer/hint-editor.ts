// The small window to write a hint (docs/07-interface.md §3.5): type a few
// letters, pick with the arrows, Enter goes to the next field and saves on
// the last one, Escape cancels. The engine checks what is written.
import type {
  HintCatalogView,
  HintFieldName,
  HintKindView,
  HintRowView,
  InputEvent,
  NamedView,
} from "../engine/tracker_wasm.js";

/** Where the hint goes and what the list allows. */
export interface HintTarget {
  list: string;
  game: string;
  kinds: HintKindView[];
  row: HintRowView;
}

const MAX_SUGGESTIONS = 8;

let open: HTMLElement | null = null;

export function closeHintEditor(): void {
  open?.remove();
  open = null;
}

function choicesOf(catalog: HintCatalogView, field: HintFieldName): NamedView[] {
  switch (field) {
    case "zone":
      return catalog.zones;
    case "goal":
      return catalog.goals;
    case "location":
      return catalog.locations;
    case "item":
      return catalog.items;
    case "text":
      return [];
  }
}

/** Entries whose name contains the typed text, best matches first. */
function matching(choices: NamedView[], typed: string): NamedView[] {
  const query = typed.trim().toLowerCase();
  if (query === "") {
    return choices.slice(0, MAX_SUGGESTIONS);
  }
  return choices
    .filter((choice) => choice.name.toLowerCase().includes(query))
    .sort(
      (left, right) =>
        Number(!left.name.toLowerCase().startsWith(query)) -
        Number(!right.name.toLowerCase().startsWith(query)),
    )
    .slice(0, MAX_SUGGESTIONS);
}

interface FieldInput {
  field: HintFieldName;
  input: HTMLInputElement;
  /** The id picked from the suggestions; free text for text fields. */
  value: () => string | undefined;
}

/** Opens the editor next to `anchor`. `send` writes the hint. */
export function openHintEditor(
  anchor: HTMLElement,
  target: HintTarget,
  catalog: HintCatalogView,
  send: (input: InputEvent) => void,
): void {
  closeHintEditor();
  const editor = document.createElement("form");
  editor.className = "hint-editor";
  open = editor;

  const kinds = catalog.kinds.filter((kind) =>
    target.kinds.some((allowed) => allowed.id === kind.id),
  );
  let kind = kinds.find((candidate) => candidate.id === target.row.kind) ?? kinds[0];
  if (kind === undefined) {
    return;
  }

  const kindSelect = document.createElement("select");
  for (const candidate of kinds) {
    const option = document.createElement("option");
    option.value = candidate.id;
    option.textContent = candidate.name;
    kindSelect.append(option);
  }
  kindSelect.value = kind.id;
  kindSelect.hidden = kinds.length < 2;

  const fieldsBox = document.createElement("div");
  fieldsBox.className = "hint-editor-fields";
  const suggestions = document.createElement("ul");
  suggestions.className = "hint-suggestions";
  const note = document.createElement("input");
  note.placeholder = "Note";
  note.value = target.row.note;
  const buttons = document.createElement("div");
  buttons.className = "hint-editor-buttons";
  const save = document.createElement("button");
  save.type = "submit";
  save.textContent = "Save";
  const clear = document.createElement("button");
  clear.type = "button";
  clear.textContent = "Clear";
  buttons.append(clear, save);

  let inputs: FieldInput[] = [];
  let active: FieldInput | undefined;
  let highlighted = 0;

  const showSuggestions = (): void => {
    suggestions.replaceChildren();
    if (active === undefined || active.field === "text" || active.input.readOnly) {
      return;
    }
    const found = matching(choicesOf(catalog, active.field), active.input.value);
    highlighted = Math.min(highlighted, Math.max(found.length - 1, 0));
    found.forEach((choice, index) => {
      const entry = document.createElement("li");
      entry.textContent = choice.name;
      entry.classList.toggle("highlighted", index === highlighted);
      entry.addEventListener("mousedown", (event) => {
        event.preventDefault();
        pick(choice);
      });
      suggestions.append(entry);
    });
  };

  const focusNext = (from: FieldInput): void => {
    const next = inputs[inputs.indexOf(from) + 1];
    if (next !== undefined) {
      next.input.focus();
    } else {
      note.focus();
    }
  };

  const pick = (choice: NamedView): void => {
    if (active === undefined) {
      return;
    }
    active.input.value = choice.name;
    active.input.dataset.id = choice.id;
    focusNext(active);
  };

  const buildFields = (): void => {
    const previous = kind?.id === target.row.kind ? target.row.values : [];
    inputs = (kind?.fields ?? []).map((field, index) => {
      const input = document.createElement("input");
      input.placeholder = field[0]?.toUpperCase() + field.slice(1);
      const written =
        previous[index] ??
        (index === 0 && field === "location" ? target.row.fixedLocation : undefined);
      if (written !== undefined && written !== null) {
        const known = choicesOf(catalog, field).find((choice) => choice.id === written);
        input.value = known?.name ?? written;
        if (field !== "text") {
          input.dataset.id = written;
        }
      }
      if (index === 0 && field === "location" && target.row.fixedLocation) {
        input.readOnly = true;
      }
      const fieldInput: FieldInput = {
        field,
        input,
        value: () => (field === "text" ? input.value.trim() || undefined : input.dataset.id),
      };
      input.addEventListener("focus", () => {
        active = fieldInput;
        highlighted = 0;
        showSuggestions();
      });
      input.addEventListener("input", () => {
        active = fieldInput;
        delete input.dataset.id;
        highlighted = 0;
        showSuggestions();
      });
      input.addEventListener("keydown", (event) => {
        active = fieldInput;
        const found = field === "text" ? [] : matching(choicesOf(catalog, field), input.value);
        if (event.key === "ArrowDown" || event.key === "ArrowUp") {
          event.preventDefault();
          const step = event.key === "ArrowDown" ? 1 : -1;
          highlighted = (highlighted + step + found.length) % Math.max(found.length, 1);
          showSuggestions();
        } else if (event.key === "Enter" && field !== "text" && !input.readOnly) {
          event.preventDefault();
          const choice = found[highlighted];
          if (choice !== undefined) {
            pick(choice);
          }
        } else if (event.key === "Enter" && input.readOnly) {
          event.preventDefault();
          focusNext(fieldInput);
        }
      });
      return fieldInput;
    });
    fieldsBox.replaceChildren(...inputs.map((fieldInput) => fieldInput.input));
  };

  const write = (values: (string | undefined)[], text: string): void => {
    if (kind === undefined) {
      return;
    }
    send({
      type: "setHint",
      list: target.list,
      index: target.row.index,
      game: target.game,
      kind: kind.id,
      values,
      note: text,
      done: target.row.done,
    });
    closeHintEditor();
  };

  kindSelect.addEventListener("change", () => {
    kind = kinds.find((candidate) => candidate.id === kindSelect.value) ?? kind;
    buildFields();
    inputs.find((fieldInput) => !fieldInput.input.readOnly)?.input.focus();
  });
  editor.addEventListener("submit", (event) => {
    event.preventDefault();
    write(
      inputs.map((fieldInput) => fieldInput.value()),
      note.value.trim(),
    );
  });
  clear.addEventListener("click", () => write([], ""));
  editor.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.stopPropagation();
      closeHintEditor();
    }
  });

  buildFields();
  editor.append(kindSelect, fieldsBox, suggestions, note, buttons);
  document.body.append(editor);
  const rect = anchor.getBoundingClientRect();
  editor.style.left = `${Math.min(rect.left, window.innerWidth - 260)}px`;
  editor.style.top = `${Math.min(rect.bottom + 4, window.innerHeight - 220)}px`;
  (inputs.find((fieldInput) => !fieldInput.input.readOnly)?.input ?? note).focus();
}
