import { h } from "./dom";
import type { Ui } from "./ctx";
import { baseName } from "./paths";

const MAX_SHOWN = 40;
let box: HTMLDialogElement | null = null;

/** Ctrl+P: a small window that searches every name and opens the chosen file or folder. */
export function showQuickOpen(ui: Pick<Ui, "host" | "tr" | "api" | "select" | "showFolder">): void {
  if (!ui.api) return;
  const api = ui.api;
  box?.remove();
  const input = h("input", { class: "search", attrs: { type: "search", placeholder: ui.tr("quickOpenHint"), "aria-label": ui.tr("quickOpenHint"), spellcheck: "false" } });
  const list = h("div", { class: "hit-list" });
  const dialog = h("dialog", { class: "quick" }, h("h2", { text: ui.tr("quickOpenTitle") }), input, list);
  let hits: string[] = [];
  let seq = 0;
  const open = (path: string): void => {
    dialog.close();
    if (path.endsWith("/")) void ui.showFolder(path.slice(0, -1));
    else void ui.select(path);
  };
  const draw = (): void => {
    list.replaceChildren(
      ...hits.slice(0, MAX_SHOWN).map((p) => {
        const clean = p.endsWith("/") ? p.slice(0, -1) : p;
        const b = h("button", { class: p.endsWith("/") ? "node dir" : "node file", attrs: { type: "button", title: clean } },
          h("span", { class: "name", text: baseName(clean) }),
          h("span", { class: "meta", text: clean.slice(0, Math.max(0, clean.length - baseName(clean).length - 1)) }));
        b.addEventListener("click", () => open(p));
        return b;
      }),
    );
  };
  let timer = 0;
  input.addEventListener("input", () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => {
      const q = input.value.trim();
      const mine = ++seq;
      if (q === "") {
        hits = [];
        return draw();
      }
      void api.search(q).then((found) => {
        if (mine !== seq) return;
        hits = found;
        draw();
      }).catch(() => undefined);
    }, 200);
  });
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter" && hits[0] !== undefined) open(hits[0]);
  });
  dialog.addEventListener("click", (e) => {
    if (e.target === dialog) dialog.close();
  });
  dialog.addEventListener("close", () => dialog.remove());
  ui.host.append(dialog);
  box = dialog;
  dialog.showModal();
  input.focus();
}
