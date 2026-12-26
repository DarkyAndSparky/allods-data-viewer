import { toAppError, type Api, type HexSums } from "./api";
import { h } from "./dom";
import type { Key } from "./i18n";
import { sumRows } from "./previews/hex-sums";

/** One side of a comparison for its checksums: where to read it and what to call it. */
export interface SumTarget {
  api: Api;
  path: string;
  name: string;
}

/** The four sums of both sides, side by side; `same` is true for a row whose two values are equal. */
export function compareRows(a: HexSums, b: HexSums): { name: string; left: string; right: string; same: boolean }[] {
  const right = new Map(sumRows(b));
  return sumRows(a).map(([name, left]) => {
    const other = right.get(name) ?? "";
    return { name, left, right: other, same: left.toLowerCase() === other.toLowerCase() };
  });
}

/** A button that checksums both compared files and shows whether they are the same bytes. */
export function sumsBar(tr: (key: Key) => string, left: SumTarget | null, right: SumTarget | null): HTMLElement {
  const run = h("button", { class: "btn", text: tr("compareSums"), attrs: { type: "button" } });
  const out = h("div", { class: "cmp-sums" });
  if (!left || !right) {
    run.disabled = true;
    return h("div", { class: "cmp-sums-bar" }, run);
  }
  run.addEventListener("click", () => {
    run.disabled = true;
    out.replaceChildren(h("p", { class: "muted", text: tr("hexSumsRunning") }));
    Promise.all([left.api.hexSums(left.path), right.api.hexSums(right.path)])
      .then(([a, b]) => {
        const rows = compareRows(a, b);
        const same = rows.every((r) => r.same);
        out.replaceChildren(
          h("p", { class: `hx-sums-verdict ${same ? "ok" : "bad"}`, text: same ? `\u2714 ${tr("compareSumsSame")}` : `\u2718 ${tr("compareSumsDiffer")}` }),
          ...rows.map((r) => h("div", { class: `hx-sums-row${r.same ? " match" : ""}` }, h("strong", { text: r.name }), h("code", { text: r.left }), h("code", { text: r.right }))),
        );
      })
      .catch((e: unknown) => out.replaceChildren(h("p", { class: "muted", text: String(toAppError(e).detail) })))
      .finally(() => (run.disabled = false));
  });
  return h("div", { class: "cmp-sums-bar" }, run, out);
}
