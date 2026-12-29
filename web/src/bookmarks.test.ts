// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { bookmarkLabel, bookmarks, isBookmarked, setBookmarkNote, toggleBookmark } from "./bookmarks";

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
  it("keeps a note on a bookmarked place only, cut to 200 characters", () => {
    expect(setBookmarkNote("/x", "hi")).toBe(false);
    toggleBookmark("/x", false);
    expect(setBookmarkNote("/x", "  texture of the hero  ")).toBe(true);
    expect(bookmarks()[0]?.note).toBe("texture of the hero");
    expect(bookmarkLabel(bookmarks()[0]!)).toBe("· /x — texture of the hero");
    setBookmarkNote("/x", "y".repeat(500));
    expect(bookmarks()[0]?.note).toHaveLength(200);
    setBookmarkNote("/x", " ");
    expect(bookmarks()[0]).toEqual({ path: "/x", dir: false });
  });
});
