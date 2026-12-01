// The panel of pack errors and warnings (docs/07-interface.md §3.10). It
// disappears as soon as the pack has no problem left.
import type { DiagnosticView } from "../engine/tracker_wasm.js";

function block(diagnostic: DiagnosticView): HTMLElement {
  const text = document.createElement("pre");
  text.className = `diagnostic diagnostic-${diagnostic.severity}`;
  text.textContent = diagnostic.fullText;
  return text;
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

  if (message !== undefined) {
    const line = document.createElement("p");
    line.textContent = message;
    content.push(line);
  }
  if (errors.length > 0) {
    const title = document.createElement("h2");
    title.textContent = `${errors.length} error${errors.length > 1 ? "s" : ""}`;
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
    summary.textContent = `${warnings.length} warning${warnings.length > 1 ? "s" : ""}`;
    details.append(summary, ...warnings.map(block));
    content.push(details);
  }

  panel.replaceChildren(...content);
  panel.hidden = content.length === 0;
  panel.classList.toggle("has-errors", errors.length > 0 || message !== undefined);
}
