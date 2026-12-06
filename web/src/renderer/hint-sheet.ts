// Hint lists written like a spreadsheet (docs/07-interface.md §3.5): one cell
// per entry. A click writes in a cell, the arrows select one, typing writes in
// it, Tab goes right and Enter goes down. Cells of a list (zones, locations…)
// suggest entries but also take free text; free cells suggest nothing. The
// engine checks and keeps what is written; this file only reads the keys and
// the catalog.
import type {
  HintCatalogView,
  HintFieldName,
  HintKindChoices,
  HintKindView,
  HintRowView,
  InputEvent,
  NamedView,
} from "../engine/tracker_wasm.js";

const MAX_SUGGESTIONS = 8;

/** The column of a cell: a field of the kind, the kind itself, or the note. */
export type HintColumn = number | "kind" | "note";

/** The cell selected now, if any. */
interface Selection {
  list: string;
  row: number;
  column: HintColumn;
}

let selection: Selection | null = null;
/** The cell being written: `close` drops the text, `keep` writes it. */
let editing: { close: () => void; keep: () => void } | null = null;

/** What the sheet needs from the page. */
export interface HintSheetContext {
  send(input: InputEvent): void;
  catalog(game: string): HintCatalogView | null;
}

/** Whether `cell` is the selected one; the renderer marks it. */
export function isSelectedCell(list: string, row: number, column: HintColumn): boolean {
  return (
    selection !== null &&
    selection.list === list &&
    selection.row === row &&
    selection.column === column
  );
}

function columnText(column: HintColumn): string {
  return String(column);
}

function parseColumn(text: string | undefined): HintColumn | null {
  if (text === "kind" || text === "note") {
    return text;
  }
  const index = Number(text);
  return text !== undefined && text !== "" && Number.isInteger(index) ? index : null;
}

/** The data attributes of a cell, as the renderer writes them. */
export function cellData(column: HintColumn): Record<string, string> {
  return { hintColumn: columnText(column) };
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

/** Entries whose name contains the typed text, those starting with it first. */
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

/** A hint list on screen and what its data attributes say. */
interface ListInfo {
  element: HTMLElement;
  list: string;
  game: string;
  kinds: HintKindView[];
}

function listOf(element: Element | null): ListInfo | null {
  const list = element?.closest<HTMLElement>(".node-hints") ?? null;
  const { hintList, hintGame, hintKinds } = list?.dataset ?? {};
  if (list === null || !hintList || !hintGame || !hintKinds) {
    return null;
  }
  return {
    element: list,
    list: hintList,
    game: hintGame,
    kinds: JSON.parse(hintKinds) as HintKindView[],
  };
}

function rowData(row: Element | null): HintRowView | null {
  const data = row instanceof HTMLElement ? row.dataset.hintRow : undefined;
  return data ? (JSON.parse(data) as HintRowView) : null;
}

function cellAt(info: ListInfo, row: number, column: HintColumn): HTMLElement | null {
  return info.element.querySelector<HTMLElement>(
    `.hint-row[data-index="${row}"] .hint-cell[data-hint-column="${columnText(column)}"]`,
  );
}

/** The columns of a line, left to right. */
function columnsOf(rowElement: Element): HintColumn[] {
  return Array.from(rowElement.querySelectorAll<HTMLElement>(".hint-cell"))
    .map((cell) => parseColumn(cell.dataset.hintColumn))
    .filter((column): column is HintColumn => column !== null);
}

/** The kind a line is written with: its own, or the first one of the list. */
function kindOf(
  info: ListInfo,
  row: HintRowView,
  catalog: HintCatalogView,
): HintKindChoices | undefined {
  const allowed = catalog.kinds.filter((kind) => info.kinds.some((one) => one.id === kind.id));
  return allowed.find((kind) => kind.id === row.kind) ?? allowed[0];
}

function select(next: Selection | null): void {
  editing?.close();
  selection = next;
  for (const cell of Array.from(document.querySelectorAll(".hint-cell.selected"))) {
    cell.classList.remove("selected");
  }
  if (next === null) {
    return;
  }
  const info = listOf(document.querySelector(`.node-hints[data-hint-list="${next.list}"]`));
  const cell = info === null ? null : cellAt(info, next.row, next.column);
  cell?.classList.add("selected");
  cell?.scrollIntoView({ block: "nearest", inline: "nearest" });
}

/** Marks the selected cell again after the list was drawn anew. */
export function markSelection(): void {
  if (selection !== null && editing === null) {
    select(selection);
  }
}

/** Writes `values` and `note` on a line, with `kind`; blank values empty it. */
function write(
  context: HintSheetContext,
  info: ListInfo,
  row: HintRowView,
  kind: HintKindChoices,
  values: (string | undefined)[],
  note: string,
): void {
  const fixed = row.fixedLocation ?? undefined;
  const written = values.some((value, index) => value !== undefined && !(index === 0 && fixed));
  context.send({
    type: "setHint",
    list: info.list,
    index: row.index,
    game: info.game,
    kind: kind.id,
    values: written || note !== "" ? values : [],
    note,
    done: row.done,
  });
}

/** The values of a line laid out for `kind`, the fixed location in front. */
function valuesFor(row: HintRowView, kind: HintKindChoices): (string | undefined)[] {
  const own = row.kind === kind.id ? row.values : [];
  return kind.fields.map((_, index) => {
    const value = own[index] ?? (index === 0 ? row.fixedLocation : undefined);
    return value ?? undefined;
  });
}

/** Moves the selection; past the last column, goes on the next line. */
function move(info: ListInfo, rowStep: number, columnStep: number): void {
  if (selection === null) {
    return;
  }
  const rows = Array.from(info.element.querySelectorAll<HTMLElement>(".hint-row"));
  const current = rows.findIndex((row) => Number(row.dataset.index) === selection?.row);
  const currentRow = rows[current];
  if (currentRow === undefined) {
    return;
  }
  const columns = columnsOf(currentRow);
  let column = columns.indexOf(selection.column) + columnStep;
  let rowIndex = current + rowStep;
  if (column >= columns.length) {
    column = 0;
    rowIndex += 1;
  } else if (column < 0) {
    column = columns.length - 1;
    rowIndex -= 1;
  }
  const target = rows[Math.min(Math.max(rowIndex, 0), rows.length - 1)];
  if (target === undefined) {
    return;
  }
  const targetColumns = columnsOf(target);
  const targetColumn = targetColumns[Math.min(column, targetColumns.length - 1)];
  if (targetColumn !== undefined) {
    select({ list: info.list, row: Number(target.dataset.index), column: targetColumn });
  }
}

/** Starts writing in the selected cell, with `typed` or what it holds. */
function edit(context: HintSheetContext, info: ListInfo, typed: string | null): void {
  if (selection === null) {
    return;
  }
  const cell = cellAt(info, selection.row, selection.column);
  const row = rowData(cell?.closest(".hint-row") ?? null);
  const catalog = context.catalog(info.game);
  const kind = row === null || catalog === null ? undefined : kindOf(info, row, catalog);
  if (cell === null || row === null || catalog === null || kind === undefined) {
    return;
  }
  const column = selection.column;
  if (column === "kind") {
    editKind(context, info, cell, row, catalog);
    return;
  }
  const field: HintFieldName = column === "note" ? "text" : (kind.fields[column] ?? "text");
  if (typeof column === "number" && column === 0 && row.fixedLocation) {
    return;
  }
  const choices = choicesOf(catalog, field);
  const input = document.createElement("input");
  input.className = "hint-cell-input";
  input.spellcheck = false;
  const shown = cell.textContent ?? "";
  input.value = typed ?? shown;
  const suggestions = document.createElement("ul");
  suggestions.className = "hint-suggestions";
  // The entries offered, then "keep the text as written" (index found.length).
  let highlighted = 0;
  let found: NamedView[] = [];

  /** The free text entry is offered when something is typed that no entry
   * is named exactly: the lists help, they do not forbid. */
  const offersFreeText = (): boolean => {
    const text = input.value.trim().toLowerCase();
    return text !== "" && !found.some((choice) => choice.name.toLowerCase() === text);
  };

  /** A suggestion is taken by default only when its name starts with the
   * text; otherwise Enter keeps the text as written. */
  const defaultHighlight = (): number => {
    const text = input.value.trim().toLowerCase();
    const first = found[0];
    if (first === undefined) {
      return 0;
    }
    return text === "" || first.name.toLowerCase().startsWith(text) ? 0 : found.length;
  };

  const showSuggestions = (): void => {
    found = choices.length === 0 ? [] : matching(choices, input.value);
    const free = choices.length > 0 && offersFreeText();
    const count = found.length + (free ? 1 : 0);
    highlighted = Math.min(highlighted, Math.max(count - 1, 0));
    suggestions.hidden = count === 0;
    const entries = found.map((choice, index) => {
      const entry = document.createElement("li");
      entry.textContent = choice.name;
      entry.classList.toggle("highlighted", index === highlighted);
      // A click takes the entry, whatever was typed, and stays on the cell.
      entry.addEventListener("mousedown", (event) => {
        event.preventDefault();
        input.value = choice.name;
        highlighted = index;
        commit(0, 0);
      });
      return entry;
    });
    if (free) {
      const entry = document.createElement("li");
      entry.className = "hint-suggestion-free";
      entry.textContent = `“${input.value.trim()}” (free text)`;
      entry.classList.toggle("highlighted", highlighted === found.length);
      entry.addEventListener("mousedown", (event) => {
        event.preventDefault();
        highlighted = found.length;
        commit(0, 0);
      });
      entries.push(entry);
    }
    suggestions.replaceChildren(...entries);
  };

  let closed = false;
  const close = (): void => {
    if (closed) {
      return;
    }
    // Removing the input blurs it, which closes again: once is enough.
    closed = true;
    editing = null;
    input.remove();
    suggestions.remove();
  };

  /** Keeps what is written, then moves: the highlighted entry of the list,
   * an entry named exactly as typed, or the text itself. */
  const commit = (rowStep: number, columnStep: number): void => {
    const text = input.value.trim();
    let value: string | undefined;
    if (text !== "") {
      const exact = choices.find((choice) => choice.name.toLowerCase() === text.toLowerCase());
      value = (exact ?? found[highlighted])?.id ?? text;
    }
    close();
    if (column === "note") {
      write(context, info, row, kind, valuesFor(row, kind), text);
    } else {
      const values = valuesFor(row, kind);
      values[column] = value;
      write(context, info, row, kind, values, row.note);
    }
    const fresh = listOf(document.querySelector(`.node-hints[data-hint-list="${info.list}"]`));
    if (fresh !== null) {
      select(selection);
      move(fresh, rowStep, columnStep);
    }
  };

  input.addEventListener("input", () => {
    highlighted = 0;
    showSuggestions();
    highlighted = defaultHighlight();
    showSuggestions();
  });
  input.addEventListener("keydown", (event) => {
    event.stopPropagation();
    const count = suggestions.childElementCount;
    if ((event.key === "ArrowDown" || event.key === "ArrowUp") && count > 0) {
      event.preventDefault();
      const step = event.key === "ArrowDown" ? 1 : -1;
      highlighted = (highlighted + step + count) % count;
      showSuggestions();
    } else if (event.key === "Enter") {
      event.preventDefault();
      commit(1, 0);
    } else if (event.key === "Tab") {
      event.preventDefault();
      commit(0, event.shiftKey ? -1 : 1);
    } else if (event.key === "Escape") {
      event.preventDefault();
      close();
      select(selection);
    }
  });
  /** Clicking elsewhere keeps what was written, as a spreadsheet does. */
  const keep = (): void => {
    if (closed) {
      return;
    }
    if (input.value === shown) {
      close();
      select(selection);
    } else {
      commit(0, 0);
    }
  };
  input.addEventListener("blur", keep);

  editing = { close, keep };
  const rect = cell.getBoundingClientRect();
  const style = getComputedStyle(cell);
  Object.assign(input.style, {
    left: `${rect.left}px`,
    top: `${rect.top}px`,
    width: `${Math.max(rect.width, 120)}px`,
    height: `${rect.height}px`,
    fontSize: style.fontSize,
    fontFamily: style.fontFamily,
    color: style.color,
  });
  suggestions.style.left = `${rect.left}px`;
  suggestions.style.top = `${rect.bottom + 2}px`;
  suggestions.style.minWidth = `${Math.max(rect.width, 160)}px`;
  document.body.append(input, suggestions);
  showSuggestions();
  highlighted = defaultHighlight();
  showSuggestions();
  input.focus();
  input.setSelectionRange(input.value.length, input.value.length);
}

/** The kind of a line, chosen in a list rather than typed. */
function editKind(
  context: HintSheetContext,
  info: ListInfo,
  cell: HTMLElement,
  row: HintRowView,
  catalog: HintCatalogView,
): void {
  const allowed = catalog.kinds.filter((kind) => info.kinds.some((one) => one.id === kind.id));
  const picker = document.createElement("select");
  picker.className = "hint-cell-input";
  for (const kind of allowed) {
    const option = document.createElement("option");
    option.value = kind.id;
    option.textContent = kind.name;
    picker.append(option);
  }
  picker.value = kindOf(info, row, catalog)?.id ?? "";
  let closed = false;
  const close = (): void => {
    if (closed) {
      return;
    }
    closed = true;
    editing = null;
    picker.remove();
  };
  picker.addEventListener("change", () => {
    const kind = allowed.find((one) => one.id === picker.value);
    close();
    if (kind !== undefined) {
      write(context, info, { ...row, kind: kind.id }, kind, valuesFor(row, kind), row.note);
    }
    select(selection);
  });
  picker.addEventListener("keydown", (event) => {
    event.stopPropagation();
    if (event.key === "Escape") {
      close();
      select(selection);
    }
  });
  picker.addEventListener("blur", () => close());
  editing = { close, keep: close };
  const rect = cell.getBoundingClientRect();
  Object.assign(picker.style, {
    left: `${rect.left}px`,
    top: `${rect.top}px`,
    width: `${Math.max(rect.width, 120)}px`,
  });
  document.body.append(picker);
  picker.focus();
}

/** Empties the selected cell. */
function clearCell(context: HintSheetContext, info: ListInfo): void {
  if (selection === null) {
    return;
  }
  const cell = cellAt(info, selection.row, selection.column);
  const row = rowData(cell?.closest(".hint-row") ?? null);
  const catalog = context.catalog(info.game);
  const kind = row === null || catalog === null ? undefined : kindOf(info, row, catalog);
  const column = selection.column;
  if (row === null || kind === undefined || row.kind === undefined || row.kind === null) {
    return;
  }
  if (column === "note") {
    write(context, info, row, kind, valuesFor(row, kind), "");
  } else if (typeof column === "number" && !(column === 0 && row.fixedLocation)) {
    const values = valuesFor(row, kind);
    values[column] = undefined;
    write(context, info, row, kind, values, row.note);
  }
  select(selection);
}

/** Listens to clicks and keys on the hint lists inside `tracker`. */
export function listenToHintSheets(tracker: HTMLElement, context: HintSheetContext): void {
  const cellOf = (target: EventTarget | null): HTMLElement | null =>
    target instanceof Element ? target.closest<HTMLElement>(".hint-cell") : null;

  const selectCell = (cell: HTMLElement): ListInfo | null => {
    const info = listOf(cell);
    const row = cell.closest<HTMLElement>(".hint-row");
    const column = parseColumn(cell.dataset.hintColumn);
    if (info === null || row === null || column === null) {
      return null;
    }
    select({ list: info.list, row: Number(row.dataset.index), column });
    return info;
  };

  // A click writes in the cell right away: the mouse works as well as the keys.
  tracker.addEventListener("click", (event) => {
    const cell = cellOf(event.target);
    const info = cell === null ? null : selectCell(cell);
    if (info !== null) {
      edit(context, info, null);
    }
  });
  tracker.addEventListener("contextmenu", (event) => {
    const row = rowData(cellOf(event.target)?.closest(".hint-row") ?? null);
    const info = listOf(cellOf(event.target));
    if (row === null || info === null) {
      return;
    }
    event.preventDefault();
    if (row.kind !== undefined && row.kind !== null) {
      context.send({ type: "toggleHintDone", list: info.list, index: row.index });
    }
  });
  document.addEventListener("mousedown", (event) => {
    const target = event.target;
    if (
      target instanceof Element &&
      !target.closest(".hint-cell, .hint-cell-input, .hint-suggestions")
    ) {
      editing?.keep();
      select(null);
    }
  });
  // Before the shortcuts of the page: a selected cell takes the keys.
  document.addEventListener(
    "keydown",
    (event) => {
      if (selection === null || editing !== null || tracker.hidden) {
        return;
      }
      const info = listOf(
        document.querySelector(`.node-hints[data-hint-list="${selection.list}"]`),
      );
      if (info === null) {
        return;
      }
      const handled = handleKey(context, info, event);
      if (handled) {
        event.preventDefault();
        event.stopPropagation();
      }
    },
    true,
  );
}

function handleKey(context: HintSheetContext, info: ListInfo, event: KeyboardEvent): boolean {
  if (event.ctrlKey || event.metaKey || event.altKey) {
    return false;
  }
  switch (event.key) {
    case "ArrowUp":
      move(info, -1, 0);
      return true;
    case "ArrowDown":
      move(info, 1, 0);
      return true;
    case "ArrowLeft":
      move(info, 0, -1);
      return true;
    case "ArrowRight":
      move(info, 0, 1);
      return true;
    case "Tab":
      move(info, 0, event.shiftKey ? -1 : 1);
      return true;
    case "Enter":
    case "F2":
      edit(context, info, null);
      return true;
    case "Delete":
    case "Backspace":
      clearCell(context, info);
      return true;
    case "Escape":
      select(null);
      return true;
    default:
      if (event.key.length === 1) {
        edit(context, info, event.key);
        return true;
      }
      return false;
  }
}
