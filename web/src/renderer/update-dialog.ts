// The "Update available" window (docs/07-interface.md §3.11): the new version,
// its release notes, then Later or Install & restart.
import type { UpdateInfo } from "../host/host.js";
import { button, dialogShell, element } from "../ui/components.js";

/** Markdown links and emphasis written as plain text. */
function plain(text: string): string {
  return text
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/[*_`]/g, "")
    .trim();
}

/**
 * The sections of the release notes: "### Features" headings and their "- "
 * lines. The version title and other paragraphs are left out.
 */
export function notesElements(notes: string): HTMLElement[] {
  const elements: HTMLElement[] = [];
  let list: HTMLUListElement | null = null;
  for (const line of notes.split("\n")) {
    const heading = /^###\s+(.*)$/.exec(line);
    const item = /^\s*[-*]\s+(.*)$/.exec(line);
    if (heading) {
      list = null;
      elements.push(element("h3", "mt-2 text-sm font-semibold text-fg", plain(heading[1] ?? "")));
    } else if (item) {
      if (list === null) {
        list = element("ul", "flex list-disc flex-col gap-1 pl-5 text-sm text-fg-muted");
        elements.push(list);
      }
      list.append(element("li", "", plain(item[1] ?? "")));
    }
  }
  return elements;
}

export interface UpdateActions {
  /** Downloads, installs and restarts; rejects with the reason it failed. */
  install(): Promise<void>;
}

export function openUpdateDialog(update: UpdateInfo, actions: UpdateActions): void {
  const { dialog, form, buttons } = dialogShell("Update available");
  dialog.classList.add("update-dialog");
  form.append(
    element(
      "p",
      "text-sm text-fg-muted",
      `BombTracker ${update.version} (you have ${update.currentVersion})`,
    ),
  );
  const notes = element(
    "div",
    "flex max-h-[var(--dialog-scroll,45vh)] flex-col gap-1 overflow-auto",
  );
  notes.append(...notesElements(update.notes ?? ""));
  if (notes.childElementCount > 0) {
    form.append(notes);
  }
  const message = element("p", "rounded-control bg-danger/10 px-3 py-2 text-sm text-danger");
  message.hidden = true;
  const later = button("Later", () => dialog.close(), { variant: "ghost" });
  const install = button(
    "Install & restart",
    () => {
      install.disabled = true;
      later.disabled = true;
      install.textContent = "Downloading…";
      message.hidden = true;
      actions.install().catch((error: unknown) => {
        install.disabled = false;
        later.disabled = false;
        install.textContent = "Try again";
        message.textContent = String(error);
        message.hidden = false;
      });
    },
    { variant: "primary" },
  );
  buttons.append(later, install);
  form.append(message, buttons);
  document.body.append(dialog);
  dialog.showModal();
}
