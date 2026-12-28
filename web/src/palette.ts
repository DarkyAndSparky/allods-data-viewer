import { h } from "./dom";
import type { Ui } from "./ctx";
import { ACTIONS, bindings, showCombo, type ActionId } from "./keymap";

let box: HTMLDialogElement | null = null;

/** Rows of the palette that match `query`: every action whose name contains all the words typed. */
export function paletteRows(query: string, tr: (k: never) => string): Array<{ id: ActionId; label: string; keys: string }> {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const keys = bindings();
  return ACTIONS.filter((a) => a.id !== "palette")
    .map((a) => ({ id: a.id, label: tr(a.label as never), keys: keys[a.id].map(showCombo).join(" · ") }))
    .filter((r) => words.every((w) => r.label.toLowerCase().includes(w) || r.keys.toLowerCase().includes(w)));
}

/** Ctrl+Shift+P: every action with its keys; typing narrows the list, Enter runs the chosen one. */
export function showPalette(ui: Pick<Ui, "host" | "tr">, run: (id: ActionId) => void): void {
  box?.remove();
  const input = h("input", { class: "search", attrs: { type: "search", placeholder: ui.tr("paletteHint"), "aria-label": ui.tr("paletteHint"), spellcheck: "false" } });
  const list = h("div", { class: "hit-list", attrs: { role: "listbox" } });
  const dialog = h("dialog", { class: "quick" }, h("h2", { text: ui.tr("paletteTitle") }), input, list);
  let rows = paletteRows("", ui.tr as never);
  let at = 0;
  const go = (id: ActionId): void => {
    dialog.close();
    // after the window is gone, so that a key that opens another window or a field can take the focus
    window.setTimeout(() => run(id), 0);
  };
  const draw = (): void => {
    list.replaceChildren(
      ...rows.map((r, i) => {
        const b = h("button", { class: i === at ? "node file active" : "node file", attrs: { type: "button", role: "option", "aria-selected": String(i === at) } },
          h("span", { class: "name", text: r.label }), h("span", { class: "meta", text: r.keys }));
        b.addEventListener("click", () => go(r.id));
        return b;
      }),
    );
    list.querySelector(".active")?.scrollIntoView?.({ block: "nearest" });
  };
  input.addEventListener("input", () => {
    rows = paletteRows(input.value, ui.tr as never);
    at = 0;
    draw();
  });
  input.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (rows.length > 0) at = (at + (e.key === "ArrowDown" ? 1 : rows.length - 1)) % rows.length;
      draw();
    } else if (e.key === "Enter") {
      const row = rows[at];
      if (!row) return;
      e.preventDefault();
      go(row.id);
    }
  });
  dialog.addEventListener("click", (e) => {
    if (e.target === dialog) dialog.close();
  });
  dialog.addEventListener("close", () => dialog.remove());
  ui.host.append(dialog);
  box = dialog;
  draw();
  dialog.showModal();
  input.focus();
}
