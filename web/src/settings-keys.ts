import { h } from "./dom";
import { tf } from "./i18n";
import { ACTIONS, bindings, comboOf, conflictOf, resetBindings, setBinding, showCombo, type Action } from "./keymap";
import type { Ui } from "./ctx";

/** The "Keyboard shortcuts" part of the settings: one row per action, with Set / Add / Default and a reset of all. */
export function keysSection(ui: Pick<Ui, "tr" | "lang">, note: (text: string) => void): HTMLElement[] {
  const box = h("div", { class: "keys-rows" });
  let capturing: (() => void) | null = null;

  const text = (a: Action): string => {
    const now = bindings()[a.id];
    return now.length === 0 ? ui.tr("keyNone") : now.map(showCombo).join("  ");
  };
  /** Waits for the next key press and gives it to `apply`; Escape cancels. */
  const capture = (button: HTMLElement, apply: (combo: string) => void): void => {
    capturing?.();
    const label = button.textContent;
    button.textContent = ui.tr("keyPressNew");
    const stop = (): void => {
      document.removeEventListener("keydown", onKey, true);
      button.textContent = label;
      capturing = null;
    };
    const onKey = (e: KeyboardEvent): void => {
      const combo = comboOf(e);
      if (combo === null) return; // a lone modifier: wait for the key itself
      e.preventDefault();
      e.stopPropagation();
      stop();
      if (e.key !== "Escape") apply(combo);
    };
    capturing = stop;
    document.addEventListener("keydown", onKey, true);
  };
  const assign = (a: Action, combo: string, keep: boolean): void => {
    const clash = conflictOf(combo, a.id);
    if (clash === "reserved") return note(tf(ui.lang, "keyReserved", { keys: showCombo(combo) }));
    if (clash !== null) return note(tf(ui.lang, "keyTaken", { keys: showCombo(combo), what: ui.tr(ACTIONS.find((x) => x.id === clash)?.label ?? "keyHelp") }));
    setBinding(a.id, keep ? [...bindings()[a.id], combo] : [combo]);
    draw();
  };
  const draw = (): void => {
    box.replaceChildren(
      ...ACTIONS.map((a) => {
        const btn = (label: string, run: (self: HTMLElement) => void): HTMLElement => {
          const b = h("button", { class: "btn", text: label, attrs: { type: "button" } });
          b.addEventListener("click", () => run(b));
          return b;
        };
        const full = bindings()[a.id].length >= 3;
        const add = btn(ui.tr("keyAdd"), (b) => capture(b, (c) => assign(a, c, true)));
        (add as HTMLButtonElement).disabled = full;
        return h(
          "div",
          { class: "tool-row key-row", attrs: { "data-action": a.id } },
          // the name and the current keys on one line, the buttons on the next
          h("div", { class: "key-head" }, h("span", { text: ui.tr(a.label) }), h("kbd", { text: text(a) })),
          h(
            "div",
            { class: "key-btns" },
            btn(ui.tr("keySet"), (b) => capture(b, (c) => assign(a, c, false))),
            add,
            btn(ui.tr("keyDefault"), () => (resetBindings(a.id), draw())),
          ),
        );
      }),
    );
  };
  draw();
  const all = h("button", { class: "btn", text: ui.tr("keyResetAll"), attrs: { type: "button" } });
  all.addEventListener("click", () => (resetBindings(), draw()));
  return [h("h3", { text: ui.tr("settingsKeys") }), h("p", { class: "muted", text: ui.tr("settingsKeysHint") }), box, h("div", { class: "tool-row" }, all)];
}
