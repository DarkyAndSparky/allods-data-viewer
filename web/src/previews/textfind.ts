import { h } from "../dom";
import type { Key } from "../i18n";

const MAX_MARKS = 2000;
const MAX_COUNT = 50000;

/**
 * Text with a find field above it: matches are highlighted (case-insensitive), `Enter` and
 * `Shift+Enter` step through them, `Escape` clears. The text is only ever set as text nodes.
 * Ctrl+F is routed to the field by the shortcut handler while the block is on screen.
 */
export function textBlock(tr: (key: Key) => string, text: string): HTMLElement {
  const input = h("input", { class: "textfind-input", attrs: { type: "search", placeholder: tr("findInText"), "aria-label": tr("findInText") } });
  const count = h("span", { class: "muted textfind-count", attrs: { role: "status", "aria-live": "polite" } });
  const step = (label: Key, mark: string, by: number): HTMLButtonElement => {
    const b = h("button", { class: "btn textfind-step", text: mark, attrs: { type: "button", title: tr(label), "aria-label": tr(label) } });
    b.addEventListener("click", () => go(by));
    return b;
  };
  const pre = h("pre", { class: "text", text });
  let starts: number[] = [];
  let needle = "";
  let at = -1;

  const marks = (): HTMLElement[] => [...pre.querySelectorAll<HTMLElement>("mark.textfind-hit")];
  const paint = (): void => {
    pre.replaceChildren();
    if (needle === "") {
      pre.append(document.createTextNode(text));
      return;
    }
    let from = 0;
    for (const s of starts.slice(0, MAX_MARKS)) {
      pre.append(document.createTextNode(text.slice(from, s)));
      pre.append(h("mark", { class: "textfind-hit", text: text.slice(s, s + needle.length) }));
      from = s + needle.length;
    }
    pre.append(document.createTextNode(text.slice(from)));
  };
  const show = (): void => {
    const all = marks();
    all.forEach((m, i) => m.classList.toggle("current", i === at));
    const current = all[at];
    if (current && typeof current.scrollIntoView === "function") current.scrollIntoView({ block: "center" }); // jsdom has none
    const total = starts.length >= MAX_COUNT ? `${MAX_COUNT}+` : String(starts.length);
    count.textContent = needle === "" ? "" : starts.length === 0 ? tr("findNone") : `${at + 1} / ${total}`;
  };
  function go(by: number): void {
    const shown = Math.min(starts.length, MAX_MARKS);
    if (shown === 0) return;
    at = (at + by + shown) % shown;
    show();
  }
  const search = (): void => {
    needle = input.value;
    starts = [];
    if (needle !== "") {
      const hay = text.toLowerCase();
      const n = needle.toLowerCase();
      for (let i = hay.indexOf(n); i >= 0 && starts.length < MAX_COUNT; i = hay.indexOf(n, i + n.length)) starts.push(i);
    }
    paint();
    at = starts.length > 0 ? 0 : -1;
    show();
  };
  input.addEventListener("input", search);
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      e.preventDefault();
      go(e.shiftKey ? -1 : 1);
    } else if (e.key === "Escape" && input.value !== "") {
      e.preventDefault();
      e.stopPropagation();
      input.value = "";
      search();
    }
  });
  const bar = h("div", { class: "textfind", attrs: { role: "search" } }, input, step("findPrev", "\u25B2", -1), step("findNext", "\u25BC", 1), count);
  return h("div", { class: "textfind-wrap" }, bar, pre);
}
