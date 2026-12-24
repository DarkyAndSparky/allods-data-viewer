// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { applyZoom, hiDpiZoom, recentPaths, rememberPath, SHORTCUTS, showHelp, setZoom, stepZoom, storedZoom } from "./shortcuts";
import { t } from "./i18n";
import { en } from "./i18n-en";

beforeEach(() => {
  localStorage.clear();
  document.body.replaceChildren();
  applyZoom(1);
});

describe("recent paths", () => {
  it("keeps the newest first, without duplicates, at most ten", () => {
    for (let i = 0; i < 12; i++) rememberPath(`/data/${i}`);
    rememberPath("/data/5");
    const list = recentPaths();
    expect(list).toHaveLength(10);
    expect(list[0]).toBe("/data/5");
    expect(list.filter((p) => p === "/data/5")).toHaveLength(1);
  });

  it("ignores empty paths and damaged storage", () => {
    rememberPath("  ");
    expect(recentPaths()).toEqual([]);
    localStorage.setItem("adv.recent", "{broken");
    expect(recentPaths()).toEqual([]);
  });
});

describe("interface zoom", () => {
  it("steps through the offered sizes, stays inside the limits and resets", () => {
    stepZoom(1);
    expect(storedZoom()).toBe(1.1);
    for (let i = 0; i < 30; i++) stepZoom(1);
    expect(storedZoom()).toBe(3);
    for (let i = 0; i < 30; i++) stepZoom(-1);
    expect(storedZoom()).toBe(0.5);
    stepZoom(0);
    expect(storedZoom()).toBe(1);
  });

  it("sets a chosen size and picks one for a large screen", () => {
    setZoom(2);
    expect(storedZoom()).toBe(2);
    setZoom(10);
    expect(storedZoom()).toBe(3);
    expect(hiDpiZoom(1920)).toBe(1);
    expect(hiDpiZoom(1366)).toBe(1);
    expect(hiDpiZoom(3840)).toBe(2);
    expect(hiDpiZoom(99999)).toBe(3);
  });

  it("ignores a stored value outside the limits", () => {
    localStorage.setItem("adv.zoom", "9");
    expect(storedZoom()).toBe(1);
  });
});

describe("the keyboard help", () => {
  it("lists every shortcut in the chosen language and has no reset button", () => {
    // jsdom has no modal dialogs; the help only needs showModal to exist.
    HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute("open", ""); };
    const host = document.body;
    showHelp({ host, tr: (k) => t("en", k) });
    const dialog = host.querySelector("dialog.help");
    expect(dialog).toBeTruthy();
    expect(dialog!.querySelectorAll("tbody tr")).toHaveLength(SHORTCUTS.length);
    expect(dialog!.textContent).toContain(en.keyBackForward);
    expect([...dialog!.querySelectorAll("button")].some((b) => b.textContent === en.resetSettings)).toBe(false);
  });
});

describe("arrows seek a video", () => {
  it("seek 10 seconds while a video is on show, but not in a text field or when the focus is on the file tree", async () => {
    const { wireShortcuts } = await import("./shortcuts");
    const seeks: number[] = [];
    const player = { seekBy: (s: number) => seeks.push(s), toggle() {}, pause() {}, isPlaying: () => false, seekTo() {}, toggleMute: () => false, playWhenReady() {} };
    const audio = document.createElement("audio");
    wireShortcuts({ host: document.body, tr: (k: string) => k, notice: document.createElement("div"), player, dockAudio: audio } as never);
    const press = (target: Element, key: string): KeyboardEvent => {
      const e = new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true });
      target.dispatchEvent(e);
      return e;
    };
    press(document.body, "ArrowRight");
    press(document.body, "ArrowLeft");
    expect(seeks).toEqual([10, -10]);
    const input = document.createElement("input");
    document.body.append(input);
    press(input, "ArrowRight");
    const node = document.createElement("button");
    node.className = "node file";
    document.body.append(node);
    press(node, "ArrowRight");
    press(node, "ArrowLeft");
    expect(seeks).toEqual([10, -10]);
  });
});
