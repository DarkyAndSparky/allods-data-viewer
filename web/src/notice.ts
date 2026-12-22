import { h } from "./dom";

const SHOW_MS = 8000;
const timers = new WeakMap<HTMLElement, ReturnType<typeof setTimeout>>();

/** Shows a message in the notice bar with a close button; it hides itself after a few seconds (unless `sticky`). */
export function showNotice(box: HTMLElement, text: string, closeLabel: string, sticky = false): void {
  const old = timers.get(box);
  if (old !== undefined) clearTimeout(old);
  const hide = (): void => {
    box.hidden = true;
    box.replaceChildren();
  };
  box.replaceChildren(h("span", { text }), closeButton(box, closeLabel));
  box.hidden = false;
  // A message that tells of a problem stays until it is closed.
  if (!sticky) timers.set(box, setTimeout(hide, SHOW_MS));
}

/** The ✕ button of a message box: hides the box and empties it. */
export function closeButton(box: HTMLElement, label: string): HTMLButtonElement {
  const close = h("button", { class: "btn icon notice-close", text: "\u2715", attrs: { type: "button", title: label, "aria-label": label } });
  close.addEventListener("click", () => {
    box.hidden = true;
    box.replaceChildren();
  });
  return close;
}
