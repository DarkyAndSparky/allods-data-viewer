// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { wireShortcuts, type ShortcutUi } from "./shortcuts";

function press(target: EventTarget = document.body): KeyboardEvent {
  const e = new KeyboardEvent("keydown", { key: " ", bubbles: true, cancelable: true });
  target.dispatchEvent(e);
  return e;
}

describe("Space key", () => {
  it("toggles the video player when there is one, not when typing or on a button", () => {
    let toggles = 0;
    const ui = {
      host: document.createElement("div"),
      tr: (k: string) => k,
      notice: document.createElement("div"),
      dockAudio: document.createElement("audio"),
      player: { toggle: () => toggles++ },
      open: () => Promise.resolve(),
    } as unknown as ShortcutUi;
    wireShortcuts(ui);
    expect(press().defaultPrevented).toBe(true);
    expect(toggles).toBe(1);
    const input = document.createElement("input");
    document.body.append(input);
    expect(press(input).defaultPrevented).toBe(false);
    const button = document.createElement("button");
    document.body.append(button);
    expect(press(button).defaultPrevented).toBe(false);
    expect(toggles).toBe(1);
  });
});
