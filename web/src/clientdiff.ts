import { h } from "./dom";
import { PAGE_SIZE, paged } from "./paging";
import type { Ui } from "./ctx";
import { tf } from "./i18n";
import { copyText } from "./shortcuts";
import { showNotice } from "./notice";
import { withBrowse } from "./pathpick";
import { toAppError } from "./api";
import { save, saved } from "./state";

export interface PakDiffRow {
  name: string;
  added: number;
  removed: number;
  changed: number;
  files: { sign: "+" | "-" | "~"; path: string }[];
  more: boolean;
}

export interface ClientDiff {
  rows: PakDiffRow[];
  onlyA: string[];
  onlyB: string[];
  unreadable: string[];
  archivesChanged: number;
  added: number;
  removed: number;
  changed: number;
}

/** Reads the text that `adv diff` prints (see docs/CLI.md). Lines it does not know are ignored. */
export function parseDiff(stdout: string): ClientDiff {
  const out: ClientDiff = { rows: [], onlyA: [], onlyB: [], unreadable: [], archivesChanged: 0, added: 0, removed: 0, changed: 0 };
  let mode: "a" | "b" | "bad" | null = null;
  for (const line of stdout.split(/\r?\n/)) {
    let m = /^~ (.+?) {2}\(\+(\d+) -(\d+) ~(\d+)\)$/.exec(line);
    if (m) {
      mode = null;
      out.rows.push({ name: m[1] ?? "", added: Number(m[2]), removed: Number(m[3]), changed: Number(m[4]), files: [], more: false });
      continue;
    }
    m = /^ {4}([+\-~]) (.+)$/.exec(line);
    if (m) {
      out.rows.at(-1)?.files.push({ sign: m[1] as "+" | "-" | "~", path: m[2] ?? "" });
      continue;
    }
    if (/^ {4}\.\.\. more/.test(line)) {
      const last = out.rows.at(-1);
      if (last) last.more = true;
      continue;
    }
    if (line.startsWith("Archives only in A:")) mode = "a";
    else if (line.startsWith("Archives only in B:")) mode = "b";
    else if (line.startsWith("Archives that could not be read:")) mode = "bad";
    else if ((m = /^Archives changed: (\d+)/.exec(line))) {
      mode = null;
      out.archivesChanged = Number(m[1]);
    } else if ((m = /^Files in changed archives: \+(\d+) -(\d+) ~(\d+)/.exec(line))) {
      out.added = Number(m[1]);
      out.removed = Number(m[2]);
      out.changed = Number(m[3]);
    } else if (mode === "a" && line.startsWith("- ")) out.onlyA.push(line.slice(2));
    else if (mode === "b" && line.startsWith("+ ")) out.onlyB.push(line.slice(2));
    else if (mode === "bad" && line.startsWith("! ")) out.unreadable.push(line.slice(2));
  }
  return out;
}

/** The rows and lists that match a filter text (case-insensitive, on archive and file names). */
export function filterDiff(d: ClientDiff, text: string): ClientDiff {
  const q = text.trim().toLowerCase();
  if (q === "") return d;
  const has = (s: string): boolean => s.toLowerCase().includes(q);
  return {
    ...d,
    rows: d.rows.filter((r) => has(r.name) || r.files.some((f) => has(f.path))).map((r) => (has(r.name) ? r : { ...r, files: r.files.filter((f) => has(f.path)) })),
    onlyA: d.onlyA.filter(has),
    onlyB: d.onlyB.filter(has),
  };
}

/** The Tools panel that compares two client folders with `adv diff`; read-only. */
export function clientDiffPanel(ui: Ui): HTMLElement {
  const field = (key: "toolDiffA" | "toolDiffB", store: string): HTMLInputElement => {
    const i = h("input", { class: "path", attrs: { type: "text", placeholder: ui.tr(key), "aria-label": ui.tr(key), spellcheck: "false" } }) as HTMLInputElement;
    i.value = saved(store) ?? "";
    return i;
  };
  const a = field("toolDiffA", "tool.diffA");
  const b = field("toolDiffB", "tool.diffB");
  const withFiles = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
  const perPak = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
  const run = h("button", { class: "btn", text: ui.tr("toolRun"), attrs: { type: "button" } }) as HTMLButtonElement;
  const copy = h("button", { class: "btn", text: ui.tr("toolDiffCopy"), attrs: { type: "button", hidden: "" } }) as HTMLButtonElement;
  const filter = h("input", { class: "search", attrs: { type: "search", placeholder: ui.tr("toolDiffFilter"), "aria-label": ui.tr("toolDiffFilter"), hidden: "" } }) as HTMLInputElement;
  const report = h("div", { class: "doctor-report" });
  let raw = "";
  let parsed: ClientDiff | null = null;

  const more = (n: number): string => tf(ui.lang, "moreRows", { n });
  const draw = (): void => {
    if (!parsed) return;
    const d = filterDiff(parsed, filter.value);
    const items: HTMLElement[] = [
      h("p", { text: tf(ui.lang, "toolDiffSummary", { n: parsed.archivesChanged, a: parsed.added, r: parsed.removed, c: parsed.changed }) }),
    ];
    const list = (key: "toolDiffOnlyA" | "toolDiffOnlyB", names: string[]): void => {
      if (names.length === 0) return;
      items.push(h("details", {}, h("summary", { text: tf(ui.lang, key, { n: names.length }) }), paged(names, PAGE_SIZE, (n) => h("div", { class: "mono", text: n }), more)));
    };
    list("toolDiffOnlyA", d.onlyA);
    list("toolDiffOnlyB", d.onlyB);
    items.push(
      paged(d.rows, PAGE_SIZE, (r) => {
        const head = `${r.name}  +${r.added} \u2212${r.removed} ~${r.changed}`;
        if (r.files.length === 0) return h("div", { class: "mono", text: head });
        const files = paged(r.files, PAGE_SIZE, (f) => h("div", { class: "mono", text: `${f.sign} ${f.path}` }), more);
        return h("details", {}, h("summary", { class: "mono", text: head }), files, ...(r.more ? [h("div", { class: "muted", text: `\u2026 ${ui.tr("toolDiffMore")}` })] : []));
      }, more),
    );
    if (d.rows.length === 0 && d.onlyA.length === 0 && d.onlyB.length === 0) items.push(h("p", { class: "muted", text: ui.tr("toolDiffNothing") }));
    if (parsed.unreadable.length > 0) items.push(h("pre", { class: "diff", text: parsed.unreadable.join("\n") }));
    report.replaceChildren(...items);
  };

  run.addEventListener("click", () => {
    const x = a.value.trim();
    const y = b.value.trim();
    if (!ui.api || x === "" || y === "") return;
    save("tool.diffA", x);
    save("tool.diffB", y);
    run.disabled = true;
    report.replaceChildren(h("p", { class: "muted", text: ui.tr("toolDiffRunning") }));
    const args = ["diff", x, y, ...(withFiles.checked ? ["--paths", "--limit", "100"] : []), ...(perPak.checked ? ["--per-archive"] : [])];
    ui.api.cliConsole(args).then(
      (r) => {
        run.disabled = false;
        if (r.code !== 0) return report.replaceChildren(h("p", { class: "muted", text: (r.stderr || r.stdout).trim() }));
        raw = r.stdout;
        parsed = parseDiff(raw);
        copy.hidden = filter.hidden = false;
        draw();
      },
      (e) => {
        run.disabled = false;
        report.replaceChildren(h("p", { class: "muted", text: String(toAppError(e).detail) }));
      },
    );
  });
  filter.addEventListener("input", draw);
  copy.addEventListener("click", () => void copyText(raw).then((ok) => showNotice(ui.notice, ui.tr(ok ? "copied" : "copyFailed"), ui.tr("close"))));

  const badge = h("span", { class: "tool-badge safe", text: ui.tr("toolBadgeSafe") });
  return h(
    "details",
    { class: "parts", attrs: { open: "" } },
    h("summary", {}, h("span", { text: ui.tr("toolDiff") }), badge),
    h("div", { class: "tool-row" }, withBrowse(a, "either", ui.dialogs, (k) => ui.tr(k)), withBrowse(b, "either", ui.dialogs, (k) => ui.tr(k)), run),
    h("div", { class: "tool-row" }, h("label", {}, withFiles, ui.tr("toolDiffPaths")), h("label", {}, perPak, ui.tr("toolDiffPer")), copy),
    h("div", { class: "tool-row" }, filter),
    report,
  );
}
