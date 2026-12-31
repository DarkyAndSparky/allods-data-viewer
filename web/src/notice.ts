import { h } from "./dom";

const SHOW_MS = 8000;
const timers = new WeakMap<HTMLElement, ReturnType<typeof setTimeout>>();

/** Shows a normal notice in the success/info palette; it hides after a few seconds unless `sticky`. */
export function showNotice(box: HTMLElement, text: string, closeLabel: string, sticky = false): void {
  const old = timers.get(box);
  if (old !== undefined) clearTimeout(old);
  const hide = (): void => {
    box.hidden = true;
    box.replaceChildren();
  };
  box.classList.remove("is-error");
  box.setAttribute("role", "status");
  box.replaceChildren(h("span", { text }), closeButton(box, closeLabel));
  box.hidden = false;
  // Sticky informational notices stay until they are closed.
  if (!sticky) timers.set(box, setTimeout(hide, SHOW_MS));
}

/** Shows a persistent error notice using the danger palette, never the success palette. */
export function showErrorNotice(box: HTMLElement, text: string, closeLabel: string): void {
  const old = timers.get(box);
  if (old !== undefined) clearTimeout(old);
  box.classList.add("is-error");
  box.setAttribute("role", "alert");
  box.replaceChildren(h("span", { text }), closeButton(box, closeLabel));
  box.hidden = false;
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
