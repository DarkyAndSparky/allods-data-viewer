import { h } from "./dom";
import { save, saved } from "./state";

const KEY = "adv.searchHistory";
const MAX = 15;
const LIST_ID = "search-history";

/** The remembered searches, newest first; damaged storage gives an empty list. */
export function searchHistory(): string[] {
  try {
    const raw: unknown = JSON.parse(saved(KEY) ?? "[]");
    return Array.isArray(raw) ? raw.filter((x): x is string => typeof x === "string").slice(0, MAX) : [];
  } catch {
    return [];
  }
}

/** Remembers a search that found something (moves it to the front). */
export function rememberSearch(q: string): void {
  const t = q.trim();
  if (t.length < 2) return;
  const list = [t, ...searchHistory().filter((x) => x !== t)].slice(0, MAX);
  save(KEY, JSON.stringify(list));
  fillHistory();
}

/** The `<datalist>` the search field points to; created on first use. */
export function historyList(): string {
  if (!document.getElementById(LIST_ID)) document.body.append(h("datalist", { attrs: { id: LIST_ID } }));
  fillHistory();
  return LIST_ID;
}

function fillHistory(): void {
  document.getElementById(LIST_ID)?.replaceChildren(...searchHistory().map((q) => h("option", { attrs: { value: q } })));
}

/** Splits `text` around the first case-insensitive match of `q`; the match is wrapped in `<mark>`. */
export function highlight(text: string, q: string): (string | HTMLElement)[] {
  const at = q === "" ? -1 : text.toLowerCase().indexOf(q.toLowerCase());
  if (at < 0) return [text];
  return [text.slice(0, at), h("mark", { text: text.slice(at, at + q.length) }), text.slice(at + q.length)].filter((x) => x !== "");
}
