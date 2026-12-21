import { describe, expect, it, vi } from "vitest";
import { parentOf, passes, summarize } from "./clients";
import type { Mark } from "./api";
import { sideInvoke, TAB_SIDES, type Invoke } from "./api";
import { tabFromSaved } from "./layout";

describe("two clients tab", () => {
  it("finds the parent folder of a virtual path", () => {
    expect(parentOf("a/b/c.txt")).toBe("a/b");
    expect(parentOf("a")).toBe("");
    expect(parentOf("")).toBe("");
  });
  it("marks every call with the side", async () => {
    const inner = vi.fn(async () => "ok");
    const call = sideInvoke(inner as unknown as Invoke, "b");
    await call("list_dir", { path: "x" });
    await call("census");
    expect(inner).toHaveBeenNthCalledWith(1, "list_dir", { path: "x", side: "b" });
    expect(inner).toHaveBeenNthCalledWith(2, "census", { side: "b" });
  });
  it("restores a saved tab and falls back to the viewer", () => {
    expect(tabFromSaved("clients")).toBe("clients");
    expect(tabFromSaved("tools")).toBe("tools");
    expect(tabFromSaved("nonsense")).toBe("view");
    expect(tabFromSaved(null)).toBe("view");
  });

  const mk = (name: string, status: Mark["status"], added = 0, removed = 0, changed = 0): Mark => ({ name, parts: [name], status, added, removed, changed, same: 0, files_a: 2, files_b: 3 });
  it("adds up the statistics of a folder", () => {
    const n = summarize([mk("a", "same"), mk("b", "differs", 1, 2, 3), mk("c", "only_a"), mk("d", "only_b"), mk("e", "differs", 4, 0, 0)]);
    expect([n.same, n.differs, n.onlyA, n.onlyB]).toEqual([1, 2, 1, 1]);
    expect([n.added, n.removed, n.changed, n.filesA, n.filesB]).toEqual([5, 2, 3, 10, 15]);
  });
  it("filters the rows of a column by what differs", () => {
    const [same, diff, a, b] = [mk("s", "same"), mk("d", "differs"), mk("a", "only_a"), mk("b", "only_b")];
    expect([same, diff, a, b].map((m) => passes(m, "differs", "a"))).toEqual([false, true, true, true]);
    expect([same, diff, a, b].map((m) => passes(m, "here", "a"))).toEqual([false, false, true, false]);
    expect([same, diff, a, b].map((m) => passes(m, "other", "a"))).toEqual([false, false, false, true]);
    expect([same, diff, a, b].map((m) => passes(m, "here", "b"))).toEqual([false, false, false, true]);
    expect(passes(same, "same", "a")).toBe(true);
    expect(passes(undefined, "all", "a")).toBe(true);
    expect(passes(undefined, "differs", "a")).toBe(false);
  });
  it("keeps the tab on sessions of its own", async () => {
    expect(TAB_SIDES).toEqual(["c", "d"]);
    const inner = vi.fn(async () => "ok");
    await sideInvoke(inner as unknown as Invoke, TAB_SIDES[0])("open_path", { path: "p" });
    expect(inner).toHaveBeenCalledWith("open_path", { path: "p", side: "c" });
  });
});
