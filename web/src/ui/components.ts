// The shared components of the design system (docs/07-interface.md §6). The
// screens build their elements here, so that every button, card or badge has
// the same look and the same hover, focus, press and disabled states.

/** One smooth transition for every state change; none when the system asks
 * for less motion. */
const MOTION =
  "transition-[background-color,color,box-shadow,opacity,transform] duration-200 ease-smooth motion-reduce:transition-none";

/** A slight press, so that a click is felt. */
const PRESS = "active:scale-[0.98] motion-reduce:active:scale-100";

/** The keyboard focus ring, the same on every control. */
const FOCUS =
  "outline-none focus-visible:ring-2 focus-visible:ring-spark/70 focus-visible:ring-offset-2 focus-visible:ring-offset-ink-950";

const DISABLED = "disabled:cursor-not-allowed disabled:opacity-50";

export type ButtonVariant = "primary" | "secondary" | "ghost" | "danger";

const BUTTON_VARIANTS: Record<ButtonVariant, string> = {
  primary: "bg-spark text-ink-950 font-semibold hover:bg-spark-strong active:bg-spark",
  secondary:
    "bg-ink-800 text-fg ring-1 ring-inset ring-white/10 hover:bg-ink-700 active:bg-ink-800",
  ghost: "text-fg-muted hover:bg-white/5 hover:text-fg active:bg-white/10",
  danger: "text-danger hover:bg-danger/10 active:bg-danger/15",
};

/** The classes of an element, its own after the shared ones. */
export function element<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  classes: string,
  text?: string,
): HTMLElementTagNameMap[K] {
  const created = document.createElement(tag);
  created.className = classes;
  if (text !== undefined) {
    created.textContent = text;
  }
  return created;
}

export interface ButtonOptions {
  variant?: ButtonVariant;
  /** A small icon before the label, as a character. */
  icon?: string;
  /** Shown on hover, and read by screen readers when there is no label. */
  title?: string;
  size?: "md" | "sm";
}

export function button(
  label: string,
  onClick: () => void,
  options: ButtonOptions = {},
): HTMLButtonElement {
  const size = options.size === "sm" ? "h-8 px-3 text-sm" : "h-10 px-4 text-sm";
  const created = element(
    "button",
    `inline-flex shrink-0 items-center justify-center gap-2 rounded-control cursor-pointer select-none ${size} ${MOTION} ${PRESS} ${FOCUS} ${DISABLED} ${BUTTON_VARIANTS[options.variant ?? "secondary"]}`,
  );
  created.type = "button";
  if (options.icon !== undefined) {
    created.append(element("span", "text-base leading-none opacity-80", options.icon));
  }
  if (label !== "") {
    created.append(label);
  }
  if (options.title !== undefined) {
    created.title = options.title;
    if (label === "") {
      created.setAttribute("aria-label", options.title);
    }
  }
  created.addEventListener("click", onClick);
  return created;
}

/** A square button with only an icon. */
export function iconButton(icon: string, title: string, onClick: () => void): HTMLButtonElement {
  const created = button("", onClick, { variant: "ghost", title, size: "sm" });
  created.classList.add("w-8", "px-0");
  created.append(element("span", "text-base leading-none", icon));
  return created;
}

/** A surface that groups content; clickable when `onClick` is given. */
export function card(onClick?: () => void): HTMLElement {
  const base = `rounded-card bg-ink-900 ring-1 ring-inset ring-white/[0.06] shadow-card`;
  if (onClick === undefined) {
    return element("div", base);
  }
  const created = element(
    "button",
    `${base} block w-full text-left cursor-pointer ${MOTION} ${FOCUS} hover:-translate-y-0.5 hover:bg-ink-850 hover:ring-white/[0.12] hover:shadow-card-hover active:translate-y-0 active:scale-[0.99] motion-reduce:hover:translate-y-0`,
  );
  created.type = "button";
  created.addEventListener("click", onClick);
  return created;
}

export type BadgeTone = "neutral" | "accent" | "success" | "warning" | "danger";

const BADGE_TONES: Record<BadgeTone, string> = {
  neutral: "bg-white/[0.06] text-fg-muted",
  accent: "bg-ink-600/40 text-fg",
  success: "bg-success/15 text-success",
  warning: "bg-warning/15 text-warning",
  danger: "bg-danger/15 text-danger",
};

export function badge(text: string, tone: BadgeTone = "neutral"): HTMLElement {
  return element(
    "span",
    `inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-xs font-medium ${BADGE_TONES[tone]}`,
    text,
  );
}

/** A titled part of a screen, with actions at the right of its title. */
export function section(
  title: string,
  actions: HTMLElement[],
  ...content: HTMLElement[]
): HTMLElement {
  const created = element("section", "flex flex-col gap-3");
  const header = element("div", "flex items-center justify-between gap-3");
  header.append(
    element("h2", "text-xs font-semibold uppercase tracking-[0.12em] text-fg-subtle", title),
  );
  if (actions.length > 0) {
    const group = element("div", "flex items-center gap-1");
    group.append(...actions);
    header.append(group);
  }
  created.append(header, ...content);
  return created;
}

/** A choice between a few views, such as the tabs of a screen. */
export function tabs<T extends string>(
  options: { value: T; label: string }[],
  active: T,
  choose: (value: T) => void,
): HTMLElement {
  const bar = element(
    "div",
    "inline-flex gap-1 self-start rounded-control bg-ink-900 p-1 ring-1 ring-inset ring-white/[0.06]",
  );
  bar.setAttribute("role", "tablist");
  for (const option of options) {
    const selected = option.value === active;
    const tab = element(
      "button",
      `h-8 rounded-[calc(var(--radius-control)-0.125rem)] px-4 text-sm cursor-pointer ${MOTION} ${FOCUS} ${selected ? "bg-ink-700 text-fg shadow-card" : "text-fg-muted hover:text-fg hover:bg-white/5"}`,
      option.label,
    );
    tab.type = "button";
    tab.setAttribute("role", "tab");
    tab.setAttribute("aria-selected", String(selected));
    tab.addEventListener("click", () => choose(option.value));
    bar.append(tab);
  }
  return bar;
}

/** A quiet line for an empty list, a loading state or a problem. */
export function note(text: string, tone: "muted" | "danger" = "muted"): HTMLElement {
  return element(
    "p",
    `rounded-card border border-dashed border-white/10 px-4 py-3 text-sm ${tone === "danger" ? "text-danger" : "text-fg-subtle"}`,
    text,
  );
}

/** The header of a screen: the logo and title, and actions at the right. */
export function screenHeader(brand: HTMLElement, ...actions: HTMLElement[]): HTMLElement {
  const header = element(
    "header",
    "sticky top-0 z-10 flex items-center justify-between gap-4 border-b border-white/[0.06] bg-ink-950/85 px-6 py-3 backdrop-blur",
  );
  const corner = element("div", "flex items-center gap-2");
  corner.append(...actions);
  header.append(brand, corner);
  return header;
}

/** A whole screen: its header, then its content in a centered column that
 * comes in with a short fade. */
export function screen(header: HTMLElement, ...content: HTMLElement[]): HTMLElement {
  const body = element(
    "div",
    "mx-auto flex w-full max-w-5xl flex-col gap-10 px-6 py-8 animate-enter motion-reduce:animate-none",
  );
  body.append(...content);
  const created = element("div", "h-full overflow-auto");
  created.append(header, body);
  return created;
}

const CONTROL = `h-10 w-full rounded-control bg-ink-900 px-3 text-sm text-fg ring-1 ring-inset ring-white/10 placeholder:text-fg-subtle hover:ring-white/20 focus:ring-2 focus:ring-spark/70 ${MOTION} outline-none ${DISABLED}`;

export function textInput(value: string, type = "text"): HTMLInputElement {
  const created = element("input", CONTROL);
  created.type = type;
  created.value = value;
  created.spellcheck = false;
  return created;
}

export function select(
  options: { value: string; label: string }[],
  value: string,
): HTMLSelectElement {
  const created = element("select", `${CONTROL} cursor-pointer pr-8`);
  for (const option of options) {
    const entry = element("option", "bg-ink-900", option.label);
    entry.value = option.value;
    created.append(entry);
  }
  created.value = value;
  return created;
}

/** A checkbox and its label, the whole line clickable. */
export function checkbox(
  label: string,
  checked: boolean,
  onChange: (checked: boolean) => void,
): {
  line: HTMLLabelElement;
  input: HTMLInputElement;
} {
  const line = element(
    "label",
    `flex cursor-pointer items-center gap-3 rounded-control px-3 py-2 text-sm hover:bg-white/5 ${MOTION}`,
  );
  const input = element("input", `h-4 w-4 cursor-pointer accent-spark ${FOCUS}`);
  input.type = "checkbox";
  input.checked = checked;
  input.addEventListener("change", () => onChange(input.checked));
  line.append(input, element("span", "", label));
  return { line, input };
}

/** A labelled control, with an optional help line under it. */
export function field(label: string, control: HTMLElement, help?: string): HTMLLabelElement {
  const created = element("label", "flex flex-col gap-1.5");
  created.append(element("span", "text-sm font-medium text-fg-muted", label), control);
  if (help !== undefined) {
    created.append(element("span", "text-xs text-fg-subtle", help));
  }
  return created;
}

/** The text of a pack problem, as a tool prints it. */
export function problemText(text: string, severity: "error" | "warning"): HTMLElement {
  return element(
    "pre",
    `m-0 overflow-x-auto whitespace-pre rounded-control bg-black/30 p-3 font-mono text-xs ${severity === "error" ? "text-danger" : "text-warning"}`,
    text,
  );
}

/** A modal window drawn in the page: a title, content and buttons. Closing
 * it, by a button or Escape, removes it. */
export function dialogShell(title: string): {
  dialog: HTMLDialogElement;
  form: HTMLFormElement;
  buttons: HTMLElement;
} {
  const dialog = element(
    "dialog",
    "ui-dialog m-auto w-[min(26rem,calc(100vw-2rem))] rounded-card bg-ink-900 p-0 text-fg shadow-dialog ring-1 ring-white/10 animate-dialog motion-reduce:animate-none",
  );
  const form = element("form", "flex flex-col gap-4 p-6");
  form.method = "dialog";
  const buttons = element("div", "mt-2 flex justify-end gap-2");
  form.append(element("h2", "m-0 text-lg font-semibold", title));
  dialog.append(form);
  dialog.addEventListener("close", () => dialog.remove());
  return { dialog, form, buttons };
}
