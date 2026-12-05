// The "Update available" window (docs/07-interface.md §3.11): the new version,
// its release notes, then Later or Install & restart.
import type { UpdateInfo } from "../host/host.js";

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
      elements.push(create("h3", "update-heading", plain(heading[1] ?? "")));
    } else if (item) {
      if (list === null) {
        list = create("ul", "update-list");
        elements.push(list);
      }
      list.append(create("li", "", plain(item[1] ?? "")));
    }
  }
  return elements;
}

export interface UpdateActions {
  /** Downloads, installs and restarts; rejects with the reason it failed. */
  install(): Promise<void>;
}

export function openUpdateDialog(update: UpdateInfo, actions: UpdateActions): void {
  const dialog = create("dialog", "room-dialog update-dialog");
  dialog.append(
    create("h2", "", "Update available"),
    create(
      "p",
      "update-versions",
      `BombTracker ${update.version} (you have ${update.currentVersion})`,
    ),
  );
  const notes = create("div", "update-notes");
  notes.append(...notesElements(update.notes ?? ""));
  if (notes.childElementCount > 0) {
    dialog.append(notes);
  }
  const message = create("p", "room-dialog-error");
  message.hidden = true;
  const later = create("button", "", "Later");
  later.type = "button";
  const install = create("button", "update-install", "Install & restart");
  install.type = "button";
  const buttons = create("div", "update-buttons");
  buttons.append(later, install);
  dialog.append(message, buttons);

  const close = (): void => {
    dialog.close();
    dialog.remove();
  };
  later.addEventListener("click", close);
  dialog.addEventListener("cancel", close);
  install.addEventListener("click", () => {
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
  });
  document.body.append(dialog);
  dialog.showModal();
}
