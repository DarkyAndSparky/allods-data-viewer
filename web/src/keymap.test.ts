// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { ACTIONS, actionFor, bindings, comboOf, conflictOf, resetBindings, setBinding, showCombo, worksWhileTyping } from "./keymap";
import { helpRows, showHelp } from "./shortcuts";
import { t } from "./i18n";

const press = (key: string, mods: Partial<KeyboardEventInit> = {}): KeyboardEvent => new KeyboardEvent("keydown", { key, ...mods });

beforeEach(() => localStorage.clear());

describe("key combinations", () => {
  it("are written the same way whatever the case, and symbols ignore Shift", () => {
    expect(comboOf(press("f", { ctrlKey: true }))).toBe("Ctrl+F");
    expect(comboOf(press("F", { ctrlKey: true, shiftKey: true }))).toBe("Ctrl+Shift+F");
    expect(comboOf(press("?", { shiftKey: true }))).toBe("?");
    expect(comboOf(press(" "))).toBe("Space");
    expect(comboOf(press("ArrowLeft", { altKey: true }))).toBe("Alt+Left");
    expect(comboOf(press("Shift", { shiftKey: true }))).toBeNull();
    expect(comboOf(press("k", { metaKey: true }))).toBeNull();
  });

  it("work in a text field only with Ctrl, Alt or as a function key", () => {
    expect(worksWhileTyping("Ctrl+F")).toBe(true);
    expect(worksWhileTyping("F1")).toBe(true);
    expect(worksWhileTyping("M")).toBe(false);
    expect(worksWhileTyping("/")).toBe(false);
  });
});

describe("remapping", () => {
  it("starts from the defaults and every default is free of clashes", () => {
    const now = bindings();
    const seen = new Set<string>();
    for (const a of ACTIONS) for (const c of now[a.id]) {
      expect(seen.has(c), c).toBe(false);
      seen.add(c);
      expect(conflictOf(c, a.id)).toBeNull();
    }
    expect(actionFor(press("p", { ctrlKey: true }))).toBe("quickOpen");
    expect(actionFor(press("?"))).toBe("help");
  });

  it("changes an action, keeps it after reload of the storage and resets it", () => {
    expect(setBinding("quickOpen", ["Ctrl+K"])).toBe(true);
    expect(actionFor(press("k", { ctrlKey: true }))).toBe("quickOpen");
    expect(actionFor(press("p", { ctrlKey: true }))).toBeNull();
    resetBindings("quickOpen");
    expect(actionFor(press("p", { ctrlKey: true }))).toBe("quickOpen");
    setBinding("mute", ["N"]);
    resetBindings();
    expect(bindings().mute).toEqual(["M"]);
  });

  it("refuses keys that are reserved or already taken, and stores nothing then", () => {
    expect(conflictOf("Escape", "mute")).toBe("reserved");
    expect(conflictOf("Alt+Left", "mute")).toBe("reserved");
    expect(conflictOf("Ctrl+F", "mute")).toBe("search");
    expect(setBinding("mute", ["Ctrl+F"])).toBe(false);
    expect(bindings().mute).toEqual(["M"]);
    expect(localStorage.getItem("adv.keys")).toBeNull();
  });

  it("ignores damaged storage and unknown actions", () => {
    localStorage.setItem("adv.keys", "{broken");
    expect(bindings().search).toEqual(["Ctrl+F", "/"]);
    localStorage.setItem("adv.keys", JSON.stringify({ nothing: ["X"], mute: [1, "N"] }));
    expect(bindings().mute).toEqual(["N"]);
  });

  it("shows a minus sign as a minus", () => {
    expect(showCombo("Ctrl+-")).toBe("Ctrl+\u2212");
  });
});

describe("the keyboard help follows the settings", () => {
  it("lists the keys as they are now", () => {
    HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute("open", ""); };
    setBinding("quickOpen", ["Ctrl+K"]);
    expect(helpRows().find(([, k]) => k === "keyQuickOpen")?.[0]).toBe("Ctrl+K");
    setBinding("mute", []);
    expect(helpRows().find(([, k]) => k === "keyMute")?.[0]).toBe("\u2014");
    showHelp({ host: document.body, tr: (k) => t("en", k) });
    const rows = [...document.querySelectorAll("dialog.help tbody tr")].map((r) => r.textContent ?? "");
    expect(rows.some((r) => r.startsWith("Ctrl+K"))).toBe(true);
    expect(rows.some((r) => r.startsWith("Ctrl+P"))).toBe(false);
  });
});

describe("the HEX key", () => {
  it("is an action with the default H, which is not used while typing", () => {
    expect(ACTIONS.find((a) => a.id === "hex")?.defaults).toEqual(["H"]);
    expect(worksWhileTyping("H")).toBe(false);
  });
});
