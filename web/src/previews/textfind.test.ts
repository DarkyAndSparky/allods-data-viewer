// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { wireShortcuts, type ShortcutUi } from "../shortcuts";
import { textBlock } from "./textfind";

const tr = (k: string): string => k;
const type = (input: HTMLInputElement, value: string): void => {
  input.value = value;
  input.dispatchEvent(new Event("input"));
};

describe("find in text", () => {
  it("highlights case-insensitively, counts and steps through the matches", () => {
    const box = textBlock(tr, "Alpha beta ALPHA gamma alpha");
    document.body.append(box);
    const input = box.querySelector<HTMLInputElement>(".textfind-input") as HTMLInputElement;
    type(input, "alpha");
    expect(box.querySelectorAll("mark.textfind-hit")).toHaveLength(3);
    expect(box.querySelector(".textfind-count")?.textContent).toBe("1 / 3");
    expect(box.querySelector("mark.current")?.textContent).toBe("Alpha");
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
    expect(box.querySelector(".textfind-count")?.textContent).toBe("2 / 3");
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", shiftKey: true }));
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", shiftKey: true }));
    expect(box.querySelector(".textfind-count")?.textContent).toBe("3 / 3");
    expect(box.querySelector("pre")?.textContent).toBe("Alpha beta ALPHA gamma alpha");
    type(input, "zzz");
    expect(box.querySelector(".textfind-count")?.textContent).toBe("findNone");
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    expect(box.querySelectorAll("mark")).toHaveLength(0);
    expect(box.querySelector("pre")?.textContent).toBe("Alpha beta ALPHA gamma alpha");
    box.remove();
  });

  it("never turns the text into markup", () => {
    const box = textBlock(tr, "<img src=x onerror=alert(1)> a<b");
    document.body.append(box);
    type(box.querySelector<HTMLInputElement>(".textfind-input") as HTMLInputElement, "img");
    expect(box.querySelector("pre img")).toBeNull();
    expect(box.querySelector("pre")?.textContent).toBe("<img src=x onerror=alert(1)> a<b");
    box.remove();
  });

  it("Ctrl+F goes to the text field when a text is shown, otherwise to the file search", () => {
    const host = document.createElement("div");
    const files = document.createElement("input");
    files.className = "search";
    host.append(files);
    document.body.append(host);
    const ui = { host, tr, notice: document.createElement("div"), dockAudio: document.createElement("audio"), open: () => Promise.resolve() } as unknown as ShortcutUi;
    wireShortcuts(ui);
    const ctrlF = (): KeyboardEvent => {
      const e = new KeyboardEvent("keydown", { key: "f", ctrlKey: true, bubbles: true, cancelable: true });
      document.body.dispatchEvent(e);
      return e;
    };
    expect(ctrlF().defaultPrevented).toBe(true);
    expect(document.activeElement).toBe(files);
    const box = textBlock(tr, "text");
    host.append(box);
    ctrlF();
    expect(document.activeElement).toBe(box.querySelector(".textfind-input"));
    box.hidden = true;
    ctrlF();
    expect(document.activeElement).toBe(files);
    host.remove();
  });
});
