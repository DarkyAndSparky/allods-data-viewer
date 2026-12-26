import { toAppError, type Api, type HexSums } from "../api";
import { h } from "../dom";
import type { Key } from "../i18n";

export type SumName = "MD5" | "SHA-256" | "CRC-32" | "Adler-32";

/** What the Sums panel needs from the workspace. */
export interface SumsEnv {
  path: string;
  api: Api;
  tr: (key: Key) => string;
  /** The selected bytes as an absolute range, if any. */
  selection(): { offset: number; length: number } | null;
  /** The bytes of the page on screen. */
  page(): { offset: number; length: number };
}

/** The rows of a result, in the order they are shown. */
export function sumRows(s: HexSums): [SumName, string][] {
  return [
    ["MD5", s.md5],
    ["SHA-256", s.sha256],
    ["CRC-32", s.crc32],
    ["Adler-32", s.adler32],
  ];
}

/**
 * Which checksum a pasted value is. Spaces, a leading `0x` and the case are ignored; a value that
 * is not hex digits, or has the length of none of them, matches nothing.
 */
export function matchSum(input: string, s: HexSums): SumName | null {
  const text = input.trim().replace(/^0x/i, "").replace(/[\s:-]/g, "").toLowerCase();
  if (!/^[0-9a-f]+$/.test(text)) return null;
  for (const [name, value] of sumRows(s)) if (value.toLowerCase() === text) return name;
  return null;
}

/** Checksums of the whole resource, the selection or the page; with a field to compare a published sum. */
export function sumsPanel(env: SumsEnv): HTMLElement {
  const { tr } = env;
  const scope = h("select", { attrs: { "aria-label": tr("hexSumsScope") } });
  for (const [value, key] of [["whole", "hexSumsWhole"], ["selection", "hexSumsSelection"], ["page", "hexSumsPage"]] as const) {
    const o = h("option", { text: tr(key) });
    o.value = value;
    scope.append(o);
  }
  const run = h("button", { class: "btn", text: tr("hexSumsCompute"), attrs: { type: "button" } });
  const status = h("p", { class: "muted" });
  const rows = h("div", {});
  const published = h("input", { attrs: { type: "text", placeholder: tr("hexSumsPublished"), "aria-label": tr("hexSumsPublished"), spellcheck: "false", autocomplete: "off" } });
  const verdict = h("p", { class: "hx-sums-verdict" });
  let result: HexSums | null = null;
  let ticket = 0;

  const check = (): void => {
    const wanted = published.value.trim();
    verdict.className = "hx-sums-verdict";
    verdict.textContent = "";
    for (const row of rows.querySelectorAll<HTMLElement>(".hx-sums-row")) row.classList.remove("match");
    if (!result || wanted === "") return;
    const name = matchSum(wanted, result);
    verdict.classList.add(name ? "ok" : "bad");
    verdict.textContent = name ? `\u2714 ${tr("hexSumsMatch")} ${name}` : `\u2718 ${tr("hexSumsNoMatch")}`;
    if (name) rows.querySelector<HTMLElement>(`.hx-sums-row[data-name="${name}"]`)?.classList.add("match");
  };

  const show = (s: HexSums): void => {
    result = s;
    rows.replaceChildren(
      ...sumRows(s).map(([name, value]) => {
        const copy = h("button", { class: "btn", text: tr("hexSumsCopy"), attrs: { type: "button" } });
        copy.addEventListener("click", () => void navigator.clipboard?.writeText(value).catch(() => undefined));
        return h("div", { class: "hx-sums-row", attrs: { "data-name": name } }, h("strong", { text: name }), h("code", { text: value }), copy);
      }),
    );
    check();
  };

  run.addEventListener("click", () => {
    const mine = ++ticket;
    let range: { offset: number; length: number } | null = null;
    if (scope.value === "selection") {
      range = env.selection();
      if (!range) return void (status.textContent = tr("hexSelectionNone"));
    } else if (scope.value === "page") range = env.page();
    status.textContent = tr("hexSumsRunning");
    run.disabled = true;
    env.api
      .hexSums(env.path, range?.offset, range?.length)
      .then((s) => {
        if (mine !== ticket) return;
        status.textContent = `${s.bytes.toLocaleString()} B`;
        show(s);
      })
      .catch((e: unknown) => {
        if (mine === ticket) status.textContent = `${tr("hexReadFailed")}: ${toAppError(e).detail}`;
      })
      .finally(() => {
        if (mine === ticket) run.disabled = false;
      });
  });
  published.addEventListener("input", check);
  return h("div", { class: "hx-sums" }, h("div", { class: "hx-search-bar" }, scope, run), status, rows, published, verdict);
}
