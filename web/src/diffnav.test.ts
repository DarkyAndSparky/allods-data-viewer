// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { countHunks, hunkStarts, showCompare, type DiffLine } from "./compare";

const flush = async (): Promise<void> => {
  for (let i = 0; i < 6; i++) await new Promise((r) => setTimeout(r, 0));
};

async function open(a: string[], b: string[]): Promise<HTMLDialogElement> {
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute("open", ""); };
  document.body.replaceChildren();
  const ui = { host: document.body, tr: (k: string) => k, lang: "en", api: null, rootLabel: "r", blobUrl: () => "" };
  const api = { preview: () => Promise.resolve({ kind: "text", text: b.join("\n"), truncated: false }) };
  await showCompare(ui as never, { name: "a.txt", source: "A", side: { kind: "text", text: a.join("\n"), cut: false } } as never, "b.txt", { api: api as never, label: "B" });
  await flush();
  return document.querySelector("dialog.compare") as HTMLDialogElement;
}

beforeEach(() => localStorage.clear());

describe("counting changed blocks", () => {
  it("counts runs of changed lines, not lines", () => {
    const d = (op: DiffLine["op"]): DiffLine => ({ op, text: "x" });
    expect(countHunks([d("same"), d("del"), d("add"), d("same"), d("add"), d("same")])).toBe(2);
    expect(countHunks([d("add"), d("add")])).toBe(1);
    expect(countHunks([d("same")])).toBe(0);
  });
});

describe("stepping through the differences", () => {
  const base = Array.from({ length: 60 }, (_, i) => `line ${i}`);
  const changed = base.map((t, i) => (i === 5 || i === 30 || i === 55 ? `${t} edited` : t));

  it("goes forward and back with the buttons, wraps around and says where it is", async () => {
    const dialog = await open(base, changed);
    const [prev, next] = [...dialog.querySelectorAll<HTMLButtonElement>(".toolbar.compact .btn.icon")];
    const where = dialog.querySelector(".diff-where") as HTMLElement;
    expect(hunkStarts(dialog.querySelector(".diff") as HTMLElement)).toHaveLength(3);
    next?.click();
    expect(where.textContent).toBe("Difference 1 of 3");
    next?.click();
    next?.click();
    expect(where.textContent).toBe("Difference 3 of 3");
    next?.click();
    expect(where.textContent).toBe("Difference 1 of 3");
    prev?.click();
    expect(where.textContent).toBe("Difference 3 of 3");
    expect(dialog.querySelectorAll(".diff-current")).toHaveLength(1);
  });

  it("answers F3 and Shift+F3 in the window", async () => {
    const dialog = await open(base, changed);
    dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "F3", bubbles: true }));
    const first = dialog.querySelector(".diff-current");
    expect(first).not.toBeNull();
    dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "F3", bubbles: true }));
    expect(dialog.querySelector(".diff-current")).not.toBe(first);
    dialog.dispatchEvent(new KeyboardEvent("keydown", { key: "F3", shiftKey: true, bubbles: true }));
    expect(dialog.querySelector(".diff-current")).toBe(first);
  });

  it("loads the next page of rows when the next difference is not drawn yet", async () => {
    const many = Array.from({ length: 800 }, (_, i) => `line ${i}`);
    const edited = many.map((t, i) => (i % 2 === 0 ? `${t} edited` : t));
    const dialog = await open(many, edited);
    const view = dialog.querySelector(".diff") as HTMLElement;
    const drawn = hunkStarts(view).length;
    expect(drawn).toBeLessThan(400);
    const next = dialog.querySelectorAll<HTMLButtonElement>(".toolbar.compact .btn.icon")[1] as HTMLButtonElement;
    for (let i = 0; i <= drawn; i++) next.click();
    expect(hunkStarts(view).length).toBeGreaterThan(drawn);
    expect(dialog.querySelectorAll(".diff-current")).toHaveLength(1);
  });
});
