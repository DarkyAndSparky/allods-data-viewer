// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { FORGETTABLE, forget } from "./settings";

describe("settings", () => {
  beforeEach(() => localStorage.clear());
  it("forgets only the chosen list", () => {
    localStorage.setItem("adv.bookmarks", "[]");
    localStorage.setItem("adv.zoom", "1.2");
    forget("adv.bookmarks");
    expect(localStorage.getItem("adv.bookmarks")).toBeNull();
    expect(localStorage.getItem("adv.zoom")).toBe("1.2");
  });
  it("lists the four remembered lists", () => {
    expect(FORGETTABLE.map(([, k]) => k)).toEqual(["adv.recent", "adv.searchHistory", "adv.bookmarks", "tool.history"]);
  });
});
