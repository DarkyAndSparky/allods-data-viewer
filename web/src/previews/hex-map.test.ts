// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Api, HexField } from "../api";
import { fieldRanges, mapPanel } from "./hex-map";

const EXAMPLE_TEMPLATE = '{"fields":[]}';
const api = (extra: object): Api => ({ hexTemplates: vi.fn().mockResolvedValue([{ name: "texture", text: EXAMPLE_TEMPLATE }]), ...extra }) as unknown as Api;

const field = (path: string, offset: number, len: number): HexField => ({ path, offset, len, type_name: "u8", value: "1" });

describe("data map", () => {
  beforeEach(() => localStorage.clear());

  it("draws only fields that own bytes", () => {
    expect(fieldRanges([field("rec", 0, 0), field("a", 0, 4), field("b", 4, 2)])).toEqual([
      { offset: 0, length: 4, colour: 0 },
      { offset: 4, length: 2, colour: 1 },
    ]);
  });

  it("sends the template to the backend, lists the fields, jumps on click and remembers the text", async () => {
    const hexTemplate = vi.fn().mockResolvedValue({ name: "T", fields: [field("magic", 0, 4), field("n", 4, 2)], truncated: false, inflated: false, error: "needs more" });
    const jump = vi.fn();
    const changed = vi.fn();
    const el = mapPanel({ path: "a.bin", api: api({ hexTemplate }), tr: ((k: string) => k) as never, jump, changed });
    const box = el.querySelector("textarea") as HTMLTextAreaElement;
    const apply = el.querySelector<HTMLButtonElement>(".hx-search-bar button");
    const library = el.querySelector("select") as HTMLSelectElement;
    await vi.waitFor(() => expect(library.options.length).toBe(2));
    library.value = "texture";
    library.dispatchEvent(new Event("change"));
    expect(box.value).toBe(EXAMPLE_TEMPLATE);
    apply?.click();
    await vi.waitFor(() => expect(el.querySelectorAll(".hx-mark-text").length).toBe(2));
    expect(hexTemplate).toHaveBeenCalledWith("a.bin", EXAMPLE_TEMPLATE);
    expect(changed).toHaveBeenLastCalledWith([{ offset: 0, length: 4, colour: 0 }, { offset: 4, length: 2, colour: 1 }]);
    expect(el.textContent).toContain("needs more");
    el.querySelectorAll<HTMLButtonElement>(".hx-mark-text")[1]?.click();
    expect(jump).toHaveBeenCalledWith(4, 2);
    const again = mapPanel({ path: "a.bin", api: api({ hexTemplate }), tr: ((k: string) => k) as never, jump, changed });
    expect((again.querySelector("textarea") as HTMLTextAreaElement).value).toBe(EXAMPLE_TEMPLATE);
  });

  it("draws nothing in the grid when the offsets are inside inflated data", async () => {
    const hexTemplate = vi.fn().mockResolvedValue({ name: "", fields: [field("a", 0, 4)], truncated: false, inflated: true, error: null });
    const changed = vi.fn();
    const el = mapPanel({ path: "z.bin", api: api({ hexTemplate }), tr: ((k: string) => k) as never, jump: vi.fn(), changed });
    el.querySelector<HTMLButtonElement>(".hx-search-bar button")?.click();
    await vi.waitFor(() => expect(el.textContent).toContain("hexMapInflated"));
    expect(changed).toHaveBeenLastCalledWith([]);
  });

  it("shows a bad template's reason instead of a list", async () => {
    const hexTemplate = vi.fn().mockRejectedValue({ code: "failed", detail: "template is not valid JSON" });
    const el = mapPanel({ path: "b.bin", api: api({ hexTemplate }), tr: ((k: string) => k) as never, jump: vi.fn(), changed: vi.fn() });
    el.querySelector<HTMLButtonElement>(".hx-search-bar button")?.click();
    await vi.waitFor(() => expect(el.textContent).toContain("not valid JSON"));
  });
});
