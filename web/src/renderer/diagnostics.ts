// The panel of pack errors and warnings (docs/07-interface.md §3.10). It
// disappears as soon as the pack has no problem left. The player can hide it
// down to a small badge, and show it again from the badge; new problems show
// it again.
import type { DiagnosticView } from "../engine/tracker_wasm.js";

function block(diagnostic: DiagnosticView): HTMLElement {
  const text = document.createElement("pre");
  text.className = `diagnostic diagnostic-${diagnostic.severity}`;
  text.textContent = diagnostic.fullText;
  return text;
}

/** The problems the player hid, as their texts; null while shown. */
let hiddenProblems: string | null = null;

function plural(count: number, word: string): string {
  return `${count} ${word}${count > 1 ? "s" : ""}`;
}

/** The small badge left when the panel is hidden; a click shows it again. */
function badge(errors: number, warnings: number, reopen: () => void): HTMLElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = "diagnostics-badge";
  const counts = [
    ...(errors > 0 ? [plural(errors, "error")] : []),
    ...(warnings > 0 ? [plural(warnings, "warning")] : []),
  ];
  button.textContent = `⚠ ${errors + warnings}`;
  button.title = `${counts.join(", ")}: show them`;
  button.addEventListener("click", reopen);
  return button;
}

/**
 * Shows `diagnostics` in `panel`. `keptPrevious` says that the last valid
 * version of the pack is still displayed despite the errors.
 */
export function showDiagnostics(
  panel: HTMLElement,
  diagnostics: DiagnosticView[],
  keptPrevious: boolean,
  message?: string,
): void {
  const errors = diagnostics.filter((diagnostic) => diagnostic.severity === "error");
  const warnings = diagnostics.filter((diagnostic) => diagnostic.severity === "warning");
  const content: HTMLElement[] = [];
  const problems = JSON.stringify([message ?? "", ...diagnostics.map((one) => one.fullText)]);
  const redraw = (): void => showDiagnostics(panel, diagnostics, keptPrevious, message);
  const anything = message !== undefined || diagnostics.length > 0;

  if (anything && hiddenProblems === problems) {
    panel.replaceChildren(
      badge(errors.length + (message === undefined ? 0 : 1), warnings.length, () => {
        hiddenProblems = null;
        redraw();
      }),
    );
    panel.hidden = false;
    panel.classList.add("collapsed");
    panel.classList.toggle("has-errors", errors.length > 0 || message !== undefined);
    return;
  }
  hiddenProblems = null;
  panel.classList.remove("collapsed");
  if (anything) {
    const hide = document.createElement("button");
    hide.type = "button";
    hide.className = "diagnostics-hide";
    hide.textContent = "Hide";
    hide.title = "Hide the problems; the badge left in the corner shows them again";
    hide.addEventListener("click", () => {
      hiddenProblems = problems;
      redraw();
    });
    content.push(hide);
  }

  if (message !== undefined) {
    const line = document.createElement("p");
    line.textContent = message;
    content.push(line);
  }
  if (errors.length > 0) {
    const title = document.createElement("h2");
    title.textContent = plural(errors.length, "error");
    content.push(title, ...errors.map(block));
    if (keptPrevious) {
      const note = document.createElement("p");
      note.className = "diagnostics-note";
      note.textContent = "The last valid version is still displayed.";
      content.push(note);
    }
  }
  if (warnings.length > 0) {
    const details = document.createElement("details");
    const summary = document.createElement("summary");
    summary.textContent = plural(warnings.length, "warning");
    details.append(summary, ...warnings.map(block));
    content.push(details);
  }

  panel.replaceChildren(...content);
  panel.hidden = content.length === 0;
  panel.classList.toggle("has-errors", errors.length > 0 || message !== undefined);
}
