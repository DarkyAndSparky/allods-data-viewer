// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { bookmarks, isBookmarked, toggleBookmark } from "./bookmarks";

describe("bookmarks", () => {
  beforeEach(() => localStorage.clear());
  it("adds, finds and removes a place", () => {
    expect(toggleBookmark("/a/b", true)).toBe(true);
    expect(isBookmarked("/a/b")).toBe(true);
    expect(toggleBookmark("/a/b", true)).toBe(false);
    expect(bookmarks()).toEqual([]);
  });
  it("keeps the newest first and at most 50", () => {
    for (let i = 0; i < 55; i++) toggleBookmark(`/p${i}`, false);
    const list = bookmarks();
    expect(list).toHaveLength(50);
    expect(list[0]?.path).toBe("/p54");
  });
  it("ignores damaged storage", () => {
    localStorage.setItem("adv.bookmarks", '[{"path":1},"x"]');
    expect(bookmarks()).toEqual([]);
    localStorage.setItem("adv.bookmarks", "{{");
    expect(bookmarks()).toEqual([]);
  });
});
