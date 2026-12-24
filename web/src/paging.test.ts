// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { paged } from "./paging";

describe("paged list", () => {
  const items = Array.from({ length: 1050 }, (_, i) => i);
  const make = (): HTMLElement => paged(items, 400, (n) => Object.assign(document.createElement("div"), { textContent: String(n), className: "r" }), (left) => `more ${left}`);
  it("shows the first page and a button with what is left", () => {
    const box = make();
    expect(box.querySelectorAll(".r").length).toBe(400);
    const b = box.querySelector("button");
    expect(b?.textContent).toBe("more 650");
    expect(b?.hasAttribute("hidden")).toBe(false);
  });
  it("adds pages until everything is shown, keeping the order", () => {
    const box = make();
    const b = box.querySelector("button");
    b?.click();
    b?.click();
    const rows = [...box.querySelectorAll(".r")].map((r) => r.textContent);
    expect(rows.length).toBe(1050);
    expect(rows[0]).toBe("0");
    expect(rows[1049]).toBe("1049");
    expect(b?.hasAttribute("hidden")).toBe(true);
  });
  it("hides the button for a short list", () => {
    const box = paged([1, 2], 400, (n) => Object.assign(document.createElement("div"), { textContent: String(n) }), () => "x");
    expect(box.querySelector("button")?.hasAttribute("hidden")).toBe(true);
  });
});

describe("paging controls", () => {
  const row = (n: number): HTMLElement => Object.assign(document.createElement("div"), { textContent: String(n), className: "r" });
  it("offers 'show all' only after three clicks on 'show more'", () => {
    const box = paged(Array.from({ length: 100 }, (_, i) => i), 10, row, (n) => `more ${n}`);
    const more = box.querySelector<HTMLButtonElement>(".more-rows");
    const all = box.querySelector<HTMLButtonElement>(".more-all");
    expect(all?.hasAttribute("hidden")).toBe(true);
    more?.click();
    more?.click();
    expect(all?.hasAttribute("hidden")).toBe(true);
    more?.click();
    expect(all?.hasAttribute("hidden")).toBe(false);
    expect(all?.textContent).toContain("60");
    all?.click();
    expect(box.querySelectorAll(".r").length).toBe(100);
    expect(all?.hasAttribute("hidden")).toBe(true);
    expect(more?.hasAttribute("hidden")).toBe(true);
  });
  it("a page size of 0 shows every row at once", () => {
    const box = paged(Array.from({ length: 5000 }, (_, i) => i), 0, row, (n) => `more ${n}`);
    expect(box.querySelectorAll(".r").length).toBe(5000);
    expect(box.querySelector(".more-rows")?.hasAttribute("hidden")).toBe(true);
  });
});
