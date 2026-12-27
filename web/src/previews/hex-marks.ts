import { h } from "../dom";
import type { Key } from "../i18n";
import { formatOffset } from "./hex-core";
import { MARK_COLOURS, MAX_MARKS, exportMarks, importMarks, loadMarks, storeMarks, type Mark } from "./hex-marks-store";

const COLOUR_NAMES: Key[] = ["hexColour0", "hexColour1", "hexColour2", "hexColour3", "hexColour4", "hexColour5", "hexColour6", "hexColour7"];

/** What the Marks panel needs from the workspace. */
export interface MarksEnv {
  path: string;
  tr: (key: Key) => string;
  selection(): { offset: number; length: number } | null;
  /** Size of the resource; 0 until the first page is read. */
  size(): number;
  jump(offset: number, length: number): void;
  /** Called with the marks whenever they change, to draw them in the grid. */
  changed(marks: Mark[]): void;
}

/** Bookmarks with a name and a comment on byte ranges of one resource, kept on this computer. */
export function marksPanel(env: MarksEnv): { el: HTMLElement; reload(): void } {
  const { tr } = env;
  let marks = loadMarks(env.path, env.size());
  let loadedSize = env.size();
  const label = h("input", { attrs: { type: "text", placeholder: tr("hexMarkName"), "aria-label": tr("hexMarkName"), maxlength: "120" } });
  const comment = h("input", { attrs: { type: "text", placeholder: tr("hexMarkComment"), "aria-label": tr("hexMarkComment"), maxlength: "500" } });
  const colour = h("select", { class: "hx-colour", attrs: { "aria-label": tr("hexMarkColour"), title: tr("hexMarkColour") } });
  for (let i = 0; i < MARK_COLOURS; i++) {
    const o = h("option", { class: `sw sw${i}`, text: `\u25CF ${tr(COLOUR_NAMES[i] ?? "hexColour0")}` });
    o.value = String(i);
    colour.append(o);
  }
  const add = h("button", { class: "btn", text: tr("hexMarkAdd"), attrs: { type: "button" } });
  const status = h("p", { class: "muted" });
  const list = h("div", {});
  const box = h("textarea", { attrs: { "aria-label": tr("hexMarkJson"), spellcheck: "false", placeholder: tr("hexMarkJson") } });
  const exportBtn = h("button", { class: "btn", text: tr("hexMarkExport"), attrs: { type: "button" } });
  const importBtn = h("button", { class: "btn", text: tr("hexMarkImport"), attrs: { type: "button" } });

  const commit = (next: Mark[]): void => {
    marks = next;
    storeMarks(env.path, marks, env.size());
    env.changed(marks);
    render();
  };

  const render = (): void => {
    list.replaceChildren(
      ...(marks.length === 0
        ? [h("span", { class: "muted", text: tr("hexMarkNone") })]
        : marks.map((m) => {
            const go = h("button", {
              class: `btn hx-mark-text hx-mark-c${m.colour}`,
              text: `0x${formatOffset(m.offset)} +${m.length}  ${m.label}${m.comment ? ` \u2014 ${m.comment}` : ""}`,
              attrs: { type: "button", title: m.comment || m.label },
            });
            go.addEventListener("click", () => env.jump(m.offset, m.length));
            const del = h("button", { class: "btn", text: "\u00D7", attrs: { type: "button", "aria-label": tr("hexMarkDelete"), title: tr("hexMarkDelete") } });
            del.addEventListener("click", () => commit(marks.filter((x) => x !== m)));
            return h("div", { class: "hx-mark" }, go, del);
          })),
    );
  };

  add.addEventListener("click", () => {
    const r = env.selection();
    if (!r) return void (status.textContent = tr("hexSelectionNone"));
    if (marks.length >= MAX_MARKS) return void (status.textContent = tr("hexMarkTooMany"));
    commit([...marks, { offset: r.offset, length: r.length, label: label.value.trim(), comment: comment.value.trim(), colour: Number(colour.value) }].sort((a, b) => a.offset - b.offset || a.length - b.length));
    label.value = "";
    comment.value = "";
    status.textContent = "";
  });
  exportBtn.addEventListener("click", () => {
    box.value = exportMarks(env.path, marks, env.size());
    void navigator.clipboard?.writeText(box.value).then(
      () => (status.textContent = tr("hexCopied")),
      () => undefined,
    );
  });
  importBtn.addEventListener("click", () => {
    const parsed = importMarks(box.value);
    if (parsed === null) return void (status.textContent = tr("hexMarkBadJson"));
    commit([...marks, ...parsed.filter((p) => !marks.some((m) => m.offset === p.offset && m.length === p.length))].slice(0, MAX_MARKS));
    status.textContent = `${parsed.length} \u2192 ${tr("hexMarkImported")}`;
  });

  render();
  env.changed(marks);
  const el = h("div", { class: "hx-marks" }, label, comment, h("div", { class: "hx-search-bar" }, colour, add), status, list, box, h("div", { class: "hx-search-bar" }, exportBtn, importBtn));
  return {
    el,
    // the size is known after the first page: marks of that size are shown
    reload() {
      if (env.size() === loadedSize) return;
      loadedSize = env.size();
      marks = loadMarks(env.path, loadedSize);
      env.changed(marks);
      render();
    },
  };
}
