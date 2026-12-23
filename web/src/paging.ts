import { h } from "./dom";
import { saved, save } from "./state";

/** The page sizes the settings offer. */
export const PAGE_SIZES = [100, 300, 1000, 3000] as const;

const storedPage = (): number => {
  const n = Number(saved("adv.pageSize"));
  return (PAGE_SIZES as readonly number[]).includes(n) ? n : 300;
};

/** Rows of a list shown at a time. Every list that grows with game data is cut into pages of this size; the person can change it in the settings (lists drawn afterwards use the new size). */
export let PAGE_SIZE = storedPage();

/** Sets and remembers the page size. */
export function setPageSize(n: number): void {
  if (!(PAGE_SIZES as readonly number[]).includes(n)) return;
  PAGE_SIZE = n;
  save("adv.pageSize", String(n));
}

/**
 * Appends `items` to `parent` a page at a time: the first `step` at once, then a button that adds the
 * next page. In a `<ul>` the button sits in an `<li>`. `more` makes the button label from what is left;
 * `after` runs after every page that the button adds (not after the first one).
 */
export function pageRows<T>(parent: HTMLElement, items: readonly T[], step: number, row: (item: T) => HTMLElement, more: (left: number) => string, after?: () => void): void {
  let shown = 0;
  const button = h("button", { class: "btn more-rows", attrs: { type: "button" } });
  const holder: HTMLElement = parent.tagName === "UL" ? h("li", { class: "more-rows-item" }, button) : button;
  const next = (): void => {
    const to = Math.min(items.length, shown + step);
    for (const it of items.slice(shown, to)) parent.insertBefore(row(it), holder);
    shown = to;
    button.textContent = more(items.length - shown);
    holder.toggleAttribute("hidden", shown >= items.length);
  };
  button.addEventListener("click", () => {
    next();
    after?.();
  });
  parent.append(holder);
  next();
}

/** A box with `items` in pages (see [`pageRows`]). */
export function paged<T>(items: readonly T[], step: number, row: (item: T) => HTMLElement, more: (left: number) => string): HTMLElement {
  const box = h("div", { class: "paged" });
  pageRows(box, items, step, row, more);
  return box;
}
