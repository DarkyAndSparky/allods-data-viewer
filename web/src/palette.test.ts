// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { paletteRows, showPalette } from "./palette";

const tr = ((k: string) => k) as never;

describe("command palette", () => {
  beforeEach(() => {
    localStorage.clear();
    document.body.replaceChildren();
    HTMLDialogElement.prototype.showModal ||= function (this: HTMLDialogElement) { this.open = true; };
    HTMLDialogElement.prototype.close ||= function (this: HTMLDialogElement) { this.open = false; this.dispatchEvent(new Event("close")); };
  });

  it("lists every action but itself, with its keys, and narrows by words or keys", () => {
    const all = paletteRows("", tr);
    expect(all.some((r) => (r.id as string) === "palette")).toBe(false);
    expect(all.find((r) => r.id === "settings")?.keys).toContain("Ctrl+,");
    expect(paletteRows("keysettings", tr).map((r) => r.id)).toEqual(["settings"]);
    expect(paletteRows("ctrl+0", tr).map((r) => r.id)).toEqual(["zoomReset"]);
    expect(paletteRows("nothing like this", tr)).toEqual([]);
  });

  it("runs the chosen action on Enter and with the arrow keys", async () => {
    const run = vi.fn();
    showPalette({ host: document.body, tr }, run);
    const input = document.querySelector("input") as HTMLInputElement;
    input.value = "keyzoom";
    input.dispatchEvent(new Event("input"));
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown" }));
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
    await new Promise((r) => setTimeout(r, 5));
    expect(run).toHaveBeenCalledWith("zoomOut");
  });
});
