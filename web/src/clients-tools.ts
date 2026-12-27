import { h } from "./dom";
import type { Api, Mark } from "./api";
import { TAB_SIDES, toAppError } from "./api";
import type { Ui } from "./ctx";
import { buildTree, renderTree, toCsv, total, type DiffEntry } from "./difftree";
import { tf, type Key } from "./i18n";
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
  /** Shows `path` in both columns. */
  goBoth(path: string, isFile: boolean): void;
}

/** Rows shown at a time in the lists of results. */
const PAGE = 300;

const csvText = (marks: Mark[]): string => {
  const q = (s: string): string => `"${s.replaceAll('"', '""')}"`;
  return ["status,name,added,removed,changed,same,files_a,files_b", ...marks.map((m) => `${m.status},${q(m.name)},${m.added},${m.removed},${m.changed},${m.same},${m.files_a},${m.files_b}`)].join("\n") + "\n";
};

/** The tree of differences, the content check, the report and the search of both clients. */
export function clientTools(ui: Ui, apiA: Api | null, hk: ClientHooks): { buttons: HTMLButtonElement[]; panel: HTMLElement } {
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

  // A check that goes on in portions: the files done so far are kept while the next ones are asked for.
  type Portion = { checked: number; different: string[]; identical: string[]; skipped: number; remaining: number };
  const portions = (run: (api: Api, base: string, offset: number) => Promise<Portion>, summaryKey: Key, diffKey: Key, sameKey: Key) => (): void => {
    if (!apiA) return;
    const api = apiA;
    const base = hk.dir();
    const sum = { checked: 0, skipped: 0, different: [] as string[], identical: [] as string[] };
    const step = (offset: number): void => {
      busy("clientsCounting");
      run(api, base, offset).then((r) => {
        sum.checked += r.checked;
        sum.skipped += r.skipped;
        sum.different.push(...r.different);
        sum.identical.push(...r.identical);
        const next = h("button", { class: "btn", text: tf(ui.lang, "clientsContentNext", { n: r.remaining }), attrs: { type: "button" } });
        next.addEventListener("click", () => step(offset + r.checked + r.skipped));
        show(
          h("p", { text: tf(ui.lang, summaryKey, { checked: sum.checked, diff: sum.different.length, same: sum.identical.length, skipped: sum.skipped }) }),
          ...(r.remaining > 0 ? [next] : []),
          ...fileList(ui.tr(diffKey), sum.different, base),
          ...fileList(ui.tr(sameKey), sum.identical, base),
        );
      }, fail);
    };
    step(0);
  };
  const content = btn("clientsContent", portions((api, base, offset) => api.compareContent(base, ...TAB_SIDES, offset), "clientsContentSummary", "clientsContentDiff", "clientsContentSame"));
  // Packs compared by the SHA-256 of the whole file (by size first), in Rust: the real "is it the same pack" check.
  const sums = btn("clientsSums", portions((api, base, offset) => api.compareSums(base, ...TAB_SIDES, offset), "clientsSumsSummary", "clientsSumsDiff", "clientsSumsSame"));

  const report = btn("clientsReport", () => {
    const text = entries.length > 0 ? toCsv(entries) : hk.marks().length > 0 ? csvText(hk.marks()) : "";
    if (text === "") return showNotice(ui.notice, ui.tr("clientsReportNone"), ui.tr("close"));
    void copyText(text).then((ok) => showNotice(ui.notice, ui.tr(ok ? "copied" : "copyFailed"), ui.tr("close")));
  });

  const save = btn("clientsReportSave", () => {
    const text = entries.length > 0 ? toCsv(entries) : hk.marks().length > 0 ? csvText(hk.marks()) : "";
    if (text === "") return showNotice(ui.notice, ui.tr("clientsReportNone"), ui.tr("close"));
    const dialogs = ui.dialogs;
    if (dialogs === null || apiA === null) return showNotice(ui.notice, ui.tr("clientsReportNoDialog"), ui.tr("close"));
    void dialogs.saveTo("differences.csv", [{ name: "CSV", extensions: ["csv"] }]).then(async (dest) => {
      if (dest === null) return;
      try {
        await apiA.saveText(dest, `\uFEFF${text}`);
        showNotice(ui.notice, tf(ui.lang, "clientsReportSaved", { path: dest }), ui.tr("close"));
      } catch (e) {
        showNotice(ui.notice, String(e), ui.tr("close"), true);
      }
    });
  });

  return { buttons: [tree, content, sums, report, save], panel };
}
