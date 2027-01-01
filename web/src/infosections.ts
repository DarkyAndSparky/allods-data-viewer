import { copyText } from "./shortcuts";
import { showNotice } from "./notice";
import { toAppError } from "./api";
import { h } from "./dom";
import { formatBytes } from "./format";
import type { Key } from "./i18n";
import { baseName } from "./paths";
import { save, saved } from "./state";
import type { Ui } from "./ctx";

/** One block of facts about the open file. New facts are added by adding a section to the list. */
export interface InfoSection {
  id: string;
  title: Key;
  /** Open by default in the side panel. */
  open: boolean;
  build: (ui: Ui) => HTMLElement | Promise<HTMLElement>;
}

/** A two-column table of `label: value` rows; a value can carry a copy button. */
function rows(ui: Ui, data: Array<[Key, string, boolean?]>): HTMLElement {
  const table = h("table", { class: "info-rows" });
  for (const [label, value, copy] of data) {
    const cell = h("td", { class: "info-value", text: value });
    if (copy) {
      const b = h("button", { class: "btn info-copy", text: ui.tr("infoCopy"), attrs: { type: "button", title: value } });
      b.addEventListener("click", () => void copyText(value).then((ok) => showNotice(ui.notice, ui.tr(ok ? "copied" : "copyFailed"), ui.tr("close"))));
      cell.append(" ", b);
    }
    table.append(h("tr", {}, h("th", { text: ui.tr(label) }), cell));
  }
  return table;
}

/** The sections for a file: what it is, where it is, and (read on demand) its size and checksums. */
export function infoSections(path: string, kindLabel: string, facts: Array<[Key, string]> = []): InfoSection[] {
  const sections = baseSections(path, kindLabel);
  if (facts.length > 0) sections.splice(1, 0, { id: "facts", title: "infoSecFacts", open: true, build: (ui) => rows(ui, facts) });
  // A model also shows the textures its parts use (the same list as `adv deps`).
  if (/\.\(geometry\)\.bin$/i.test(path)) sections.splice(2, 0, linksSection(path));
  return sections;
}

function linksSection(path: string): InfoSection {
  return {
    id: "links",
    title: "infoSecLinks",
    open: true,
    build: async (ui) => {
      if (!ui.api) return h("p", { class: "muted", text: "" });
      try {
        const deps = await ui.api.modelDeps(path);
        if (deps.length === 0) return h("p", { class: "muted", text: ui.tr("infoNoLinks") });
        const list = h("ul", { class: "info-links" });
        for (const d of deps) {
          const label = `${d.part} · ${d.role}`;
          const target = d.path;
          const item = h("li", {}, h("span", { class: "muted", text: `${label}: ` }));
          if (target) {
            const b = h("button", { class: "linklike", text: baseName(target), attrs: { type: "button", title: target } });
            b.addEventListener("click", () => void ui.select(target));
            item.append(b);
          } else {
            item.append(h("span", { class: "muted", text: `${d.resource} (${ui.tr("infoMissing")})` }));
          }
          list.append(item);
        }
        return list;
      } catch (e) {
        return h("p", { class: "muted", text: toAppError(e).detail });
      }
    },
  };
}

function baseSections(path: string, kindLabel: string): InfoSection[] {
  const slash = path.lastIndexOf("/");
  return [
    {
      id: "file",
      title: "infoSecFile",
      open: true,
      build: (ui) => rows(ui, [["infoName", baseName(path)], ...(kindLabel ? [["infoKind", kindLabel] as [Key, string]] : [])]),
    },
    {
      id: "where",
      title: "infoSecWhere",
      open: false,
      build: (ui) => rows(ui, [["infoPath", path, true], ["infoFolder", slash > 0 ? path.slice(0, slash) : "/", true]]),
    },
    {
      id: "sums",
      title: "infoSecSums",
      open: false,
      build: async (ui) => {
        if (!ui.api) return h("p", { class: "muted", text: "" });
        try {
          const s = await ui.api.hexSums(path);
          return rows(ui, [["infoSize", `${formatBytes(s.bytes)} (${s.bytes})`], ["infoCrc", s.crc32, true], ["infoMd5", s.md5, true], ["infoSha", s.sha256, true]]);
        } catch (e) {
          return h("p", { class: "muted", text: toAppError(e).detail });
        }
      },
    },
  ];
}

/** Side panel: collapsible sections; a section is built when first opened; open state is remembered. */
export function accordion(ui: Ui, sections: InfoSection[]): HTMLElement {
  const box = h("div", { class: "info-sections" });
  for (const sec of sections) {
    const key = `adv.infoOpen.${sec.id}`;
    const stored = saved(key);
    const det = h("details", { class: "info-section" }, h("summary", { text: ui.tr(sec.title) }));
    const body = h("div", { class: "info-body" });
    det.append(body);
    let built = false;
    const fill = (): void => {
      if (built) return;
      built = true;
      body.append(h("p", { class: "muted", text: ui.tr("loading") }));
      void Promise.resolve(sec.build(ui)).then((el) => body.replaceChildren(el));
    };
    det.open = stored === null ? sec.open : stored === "1";
    if (det.open) fill();
    det.addEventListener("toggle", () => {
      save(key, det.open ? "1" : "0");
      if (det.open) fill();
    });
    box.append(det);
  }
  return box;
}

/** The "Information" tab: every section open, as a form. */
export function infoForm(ui: Ui, sections: InfoSection[]): HTMLElement {
  const form = h("div", { class: "info-form" });
  for (const sec of sections) {
    const body = h("div", { class: "info-body" }, h("p", { class: "muted", text: ui.tr("loading") }));
    form.append(h("section", { class: "info-section" }, h("h3", { text: ui.tr(sec.title) }), body));
    void Promise.resolve(sec.build(ui)).then((el) => body.replaceChildren(el));
  }
  return form;
}
