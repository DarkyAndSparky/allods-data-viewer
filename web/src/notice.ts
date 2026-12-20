import { h } from "./dom";

const SHOW_MS = 8000;
const timers = new WeakMap<HTMLElement, ReturnType<typeof setTimeout>>();

/** Shows a message in the notice bar with a close button; it hides itself after a few seconds. */
export function showNotice(box: HTMLElement, text: string, closeLabel: string): void {
  const old = timers.get(box);
  if (old !== undefined) clearTimeout(old);
  const close = h("button", { class: "btn icon notice-close", text: "\u2715", attrs: { type: "button", title: closeLabel, "aria-label": closeLabel } });
  const hide = (): void => {
    box.hidden = true;
    box.replaceChildren();
  };
  close.addEventListener("click", hide);
  box.replaceChildren(h("span", { text }), close);
  box.hidden = false;
  timers.set(box, setTimeout(hide, SHOW_MS));
}
