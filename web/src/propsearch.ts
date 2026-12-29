import { h } from "./dom";
import type { Ui } from "./ctx";
import { formatBytes } from "./format";
import { toAppError, type QueryArgs } from "./api";

const KINDS = ["", "model", "texture", "animation", "audio", "video", "text", "database", "other"];
let box: HTMLDialogElement | null = null;

const num = (box: HTMLInputElement): number | undefined => {
  const n = Number(box.value.trim());
  return box.value.trim() !== "" && Number.isFinite(n) && n >= 0 ? Math.floor(n) : undefined;
};

/** Ctrl+Shift+F: find files by kind, name, size and texture size (the same search as `adv query`). */
export function showPropSearch(ui: Pick<Ui, "host" | "tr" | "api" | "select" | "searchScope">): void {
  if (!ui.api) return;
  const api = ui.api;
  box?.remove();
  const field = (label: Parameters<Ui["tr"]>[0], input: HTMLElement): HTMLElement => h("label", { class: "prop-field" }, h("span", { text: ui.tr(label) }), input);
  const kind = h("select", { attrs: { "aria-label": ui.tr("propKind") } },
    ...KINDS.map((k) => h("option", { text: k === "" ? ui.tr("propAny") : k, attrs: { value: k } })));
  const name = h("input", { attrs: { type: "text", placeholder: "*.(Texture).bin", spellcheck: "false" } });
  const minSize = h("input", { attrs: { type: "number", min: "0", placeholder: "bytes" } });
  const minW = h("input", { attrs: { type: "number", min: "0", placeholder: "px" } });
  const minH = h("input", { attrs: { type: "number", min: "0", placeholder: "px" } });
  const minV = h("input", { attrs: { type: "number", min: "0", placeholder: "n" } });
  const maxV = h("input", { attrs: { type: "number", min: "0", placeholder: "n" } });
  const go = h("button", { class: "btn", text: ui.tr("propFind"), attrs: { type: "button" } });
  const status = h("p", { class: "muted", attrs: { role: "status" } });
  const list = h("div", { class: "hit-list" });
  const dialog = h("dialog", { class: "quick" }, h("h2", { text: ui.tr("propTitle") }),
    h("div", { class: "prop-form" }, field("propKind", kind), field("propName", name), field("propMinSize", minSize),
      field("propMinWidth", minW), field("propMinHeight", minH), field("propMinVertices", minV), field("propMaxVertices", maxV), go), status, list);
  const run = async (): Promise<void> => {
    const q: QueryArgs = { under: ui.searchScope() ?? "", kind: kind.value || undefined, name: name.value.trim() || undefined,
      minSize: num(minSize), minWidth: num(minW), minHeight: num(minH), minVertices: num(minV), maxVertices: num(maxV), limit: 200 };
    status.textContent = ui.tr("loading");
    list.replaceChildren();
    try {
      const hits = await api.queryFiles(q);
      status.textContent = ui.tr(hits.length >= q.limit ? "propMore" : "propFound").replace("{n}", String(hits.length));
      list.replaceChildren(...hits.map((r) => {
        const px = r.width !== null && r.height !== null ? ` · ${r.width}×${r.height}` : r.vertices != null ? ` · ${r.vertices} ${ui.tr("propVertices")}` : "";
        const b = h("button", { class: "node file", attrs: { type: "button", title: r.path } },
          h("span", { class: "name", text: r.path.slice(r.path.lastIndexOf("/") + 1) }),
          h("span", { class: "meta", text: `${r.kind} · ${formatBytes(r.size)}${px} · ${r.path}` }));
        b.addEventListener("click", () => { dialog.close(); void ui.select(r.path); });
        return b;
      }));
    } catch (e) {
      status.textContent = toAppError(e).detail;
    }
  };
  go.addEventListener("click", () => void run());
  dialog.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && (e.target instanceof HTMLInputElement)) { e.preventDefault(); void run(); }
  });
  dialog.addEventListener("click", (e) => { if (e.target === dialog) dialog.close(); });
  dialog.addEventListener("close", () => dialog.remove());
  ui.host.append(dialog);
  box = dialog;
  dialog.showModal();
  name.focus();
}
