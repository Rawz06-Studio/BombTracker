// Confirmations, messages and a one-line question, drawn in the page. The
// web uses them; the desktop uses the system's own boxes and windows
// instead (docs/07-interface.md §5).
import { button, dialogShell, element, field, textInput } from "../ui/components.js";

function paragraph(text: string): HTMLElement {
  return element("p", "text-sm text-fg-muted whitespace-pre-line", text);
}

/** Asks the player to confirm; resolves with their answer. */
export function confirmDialog(text: string, okLabel: string): Promise<boolean> {
  return new Promise((resolve) => {
    let confirmed = false;
    const { dialog, form, buttons } = dialogShell("BombTracker");
    dialog.classList.add("confirm-dialog");
    const ok = button(
      okLabel,
      () => {
        confirmed = true;
        dialog.close();
      },
      { variant: "primary" },
    );
    buttons.append(
      button("Cancel", () => dialog.close(), { variant: "ghost" }),
      ok,
    );
    form.append(paragraph(text), buttons);
    dialog.addEventListener("close", () => resolve(confirmed));
    document.body.append(dialog);
    dialog.showModal();
    ok.focus();
  });
}

/** Tells the player something; resolves once they close it. */
export function messageDialog(text: string): Promise<void> {
  return new Promise((resolve) => {
    const { dialog, form, buttons } = dialogShell("BombTracker");
    dialog.classList.add("message-dialog");
    const ok = button("OK", () => dialog.close(), { variant: "primary" });
    buttons.append(ok);
    form.append(paragraph(text), buttons);
    dialog.addEventListener("close", () => resolve());
    document.body.append(dialog);
    dialog.showModal();
    ok.focus();
  });
}

/** What the one-line question asks. */
export interface TextQuestion {
  title: string;
  label: string;
  value: string;
  okLabel: string;
}

/** Asks for one line of text; `answer` gets it, or nothing if cancelled. */
export function openTextDialog(
  question: TextQuestion,
  answer: (text: string) => void,
): HTMLDialogElement {
  const { dialog, form, buttons } = dialogShell(question.title);
  dialog.classList.add("text-dialog");
  const input = textInput(question.value);
  input.required = true;
  const ok = button(question.okLabel, () => {}, { variant: "primary" });
  ok.type = "submit";
  buttons.append(
    button("Cancel", () => dialog.close(), { variant: "ghost" }),
    ok,
  );
  form.append(field(question.label, input), buttons);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    const text = input.value.trim();
    if (text !== "") {
      dialog.close();
      answer(text);
    }
  });
  document.body.append(dialog);
  dialog.showModal();
  input.select();
  return dialog;
}
