import { h } from "./dom";
import type { Api, Mark } from "./api";
import { TAB_SIDES, toAppError } from "./api";
import type { Ui } from "./ctx";
import { buildTree, renderTree, toCsv, total, type DiffEntry } from "./difftree";
import { tf } from "./i18n";
import { showNotice } from "./notice";
import { paged } from "./paging";
import { joinPath } from "./paths";
import { copyText } from "./shortcuts";

/** What the extra tools of the "Two clients" tab need from the two columns. */
export interface ClientHooks {
  /** The folder both columns show, "" when they show different folders. */
  dir(): string;
  /** The marks of that folder. */
  marks(): Mark[];
  /** Shows `path` in one column (a folder is opened, a file is chosen). */
  go(side: "a" | "b", path: string, isFile: boolean): void;
  /** Shows `path` in both columns. */
  goBoth(path: string, isFile: boolean): void;
}

/** Rows shown at a time in the lists of results. */
const PAGE = 300;
const SEARCH_START = 300;
const SEARCH_MAX = 20_000;

const csvText = (marks: Mark[]): string => {
  const q = (s: string): string => `"${s.replaceAll('"', '""')}"`;
  return ["status,name,added,removed,changed,same,files_a,files_b", ...marks.map((m) => `${m.status},${q(m.name)},${m.added},${m.removed},${m.changed},${m.same},${m.files_a},${m.files_b}`)].join("\n") + "\n";
};

/** The tree of differences, the content check, the report and the search of both clients. */
export function clientTools(ui: Ui, apiA: Api | null, apiB: Api | null, hk: ClientHooks): { bar: HTMLElement; panel: HTMLElement } {
  const panel = h("div", { class: "clients-panel", attrs: { hidden: "" } });
  let entries: DiffEntry[] = [];
  const fail = (e: unknown): void => {
    panel.replaceChildren(h("p", { class: "muted", text: String(toAppError(e).detail) }));
  };
  const show = (...nodes: HTMLElement[]): void => {
    const close = h("button", { class: "btn icon", text: "\u2715", attrs: { type: "button", title: ui.tr("close"), "aria-label": ui.tr("close") } });
    close.addEventListener("click", () => panel.toggleAttribute("hidden", true));
    panel.replaceChildren(h("div", { class: "toolbar" }, h("span"), close), ...nodes);
    panel.toggleAttribute("hidden", false);
  };
  const busy = (key: "clientsCounting"): void => show(h("p", { class: "muted", text: ui.tr(key) }));
  const btn = (key: Parameters<Ui["tr"]>[0], run: () => void): HTMLButtonElement => {
    const b = h("button", { class: "btn", text: ui.tr(key), attrs: { type: "button" } }) as HTMLButtonElement;
    b.addEventListener("click", run);
    return b;
  };

  const tree = btn("clientsTree", () => {
    if (!apiA) return;
    const base = hk.dir();
    busy("clientsCounting");
    apiA.compareTree(base, ...TAB_SIDES).then((r) => {
      entries = r.entries.map((e) => ({ ...e, path: joinPath(base, e.path) }));
      const t = buildTree(r.entries);
      const pick = (path: string, isFile: boolean): void => hk.goBoth(joinPath(base, path), isFile);
      show(
        h("p", { text: tf(ui.lang, "clientsTreeSummary", { n: total(t), add: t.added, rem: t.removed, chg: t.changed }) + (r.truncated ? ` ${ui.tr("clientsTreeCut")}` : "") }),
        renderTree(t, (n) => tf(ui.lang, "clientsMoreFiles", { n }), pick),
      );
    }, fail);
  });

  const more = (n: number): string => tf(ui.lang, "clientsMoreFiles", { n });
  const fileList = (title: string, items: string[], base: string): HTMLElement[] =>
    items.length === 0
      ? []
      : [
          h("strong", { text: `${title}: ${items.length}` }),
          h(
            "div",
            { class: "dt" },
            paged(items, PAGE, (p) => {
              const row = h("div", { class: "dt-file", text: p });
              row.addEventListener("click", () => hk.goBoth(joinPath(base, p), true));
              return row;
            }, more),
          ),
        ];

  // The content check goes on in portions: the files read so far are kept while the next ones are asked for.
  const content = btn("clientsContent", () => {
    if (!apiA) return;
    const base = hk.dir();
    const sum = { checked: 0, skipped: 0, different: [] as string[], identical: [] as string[] };
    const step = (offset: number): void => {
      busy("clientsCounting");
      apiA.compareContent(base, ...TAB_SIDES, offset).then((r) => {
        sum.checked += r.checked;
        sum.skipped += r.skipped;
        sum.different.push(...r.different);
        sum.identical.push(...r.identical);
        const next = h("button", { class: "btn", text: tf(ui.lang, "clientsContentNext", { n: r.remaining }), attrs: { type: "button" } });
        next.addEventListener("click", () => step(offset + r.checked + r.skipped));
        show(
          h("p", { text: tf(ui.lang, "clientsContentSummary", { checked: sum.checked, diff: sum.different.length, same: sum.identical.length, skipped: sum.skipped }) }),
          ...(r.remaining > 0 ? [next] : []),
          ...fileList(ui.tr("clientsContentDiff"), sum.different, base),
          ...fileList(ui.tr("clientsContentSame"), sum.identical, base),
        );
      }, fail);
    };
    step(0);
  });

  const report = btn("clientsReport", () => {
    const text = entries.length > 0 ? toCsv(entries) : hk.marks().length > 0 ? csvText(hk.marks()) : "";
    if (text === "") return showNotice(ui.notice, ui.tr("clientsReportNone"), ui.tr("close"));
    void copyText(text).then((ok) => showNotice(ui.notice, ui.tr(ok ? "copied" : "copyFailed"), ui.tr("close")));
  });

  const q = h("input", { class: "search", attrs: { type: "search", placeholder: ui.tr("clientsSearch"), "aria-label": ui.tr("clientsSearch") } }) as HTMLInputElement;
  const search = (limit = SEARCH_START): void => {
    const text = q.value.trim();
    if (text === "" || !apiA || !apiB) return;
    Promise.all([apiA.search(text, undefined, limit), apiB.search(text, undefined, limit).catch(() => [] as string[])]).then(([ra, rb]) => {
      const col = (side: "a" | "b", title: string, hits: string[]): HTMLElement => {
        const rows = paged(hits, PAGE, (p) => {
          const dir = p.endsWith("/");
          const row = h("div", { class: "dt-file", text: p });
          row.addEventListener("click", () => hk.go(side, dir ? p.slice(0, -1) : p, !dir));
          return row;
        }, more);
        return h("div", {}, h("strong", { text: `${title}: ${hits.length}` }), h("div", { class: "dt" }, rows));
      };
      const capped = Math.max(ra.length, rb.length) >= limit && limit < SEARCH_MAX;
      const deeper = h("button", { class: "btn", text: tf(ui.lang, "clientsSearchMore", { n: Math.min(limit * 4, SEARCH_MAX) }), attrs: { type: "button" } });
      deeper.addEventListener("click", () => search(Math.min(limit * 4, SEARCH_MAX)));
      show(...(capped ? [h("p", { class: "muted", text: tf(ui.lang, "clientsSearchCapped", { n: limit }) }), deeper] : []), h("div", { class: "clients-cols" }, col("a", ui.tr("clientsA"), ra), col("b", ui.tr("clientsB"), rb)));
    }, fail);
  };
  q.addEventListener("keydown", (e) => e.key === "Enter" && search());

  return { bar: h("div", { class: "tool-row clients-bar" }, tree, content, report, q, btn("clientsFind", () => search())), panel };
}
