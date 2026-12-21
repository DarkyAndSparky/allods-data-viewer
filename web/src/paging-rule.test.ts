import { describe, expect, it } from "vitest";

/**
 * The rule for every place that lists game data: rows come a page at a time (`paging.ts`), never
 * thousands at once. A new list must be added here; a list that is built another way must say so.
 */
const sources = import.meta.glob(["./*.ts", "./previews/*.ts", "!./**/*.test.ts"], { query: "?raw", import: "default", eager: true }) as Record<string, string>;
const source = (file: string): string => sources[`./${file}`] ?? "";

const PAGED = ["tree.ts", "folder.ts", "previews/audio.ts", "clients.ts", "clients-tools.ts", "difftree.ts", "clientdiff.ts"];

describe("lists are paged", () => {
  for (const file of PAGED) {
    it(`${file} uses paging.ts`, () => {
      const src = source(file);
      expect(src.length).toBeGreaterThan(0);
      expect(src).toMatch(/from "\.\.?\/paging"/);
    });
  }
  it("the name search has its own pages and asks for enough hits", () => {
    const src = source("search.ts");
    expect(src).toContain("HITS_PAGE");
    expect(src).toMatch(/search\(q, ui\.searchScope\(\), SEARCH_LIMIT\)/);
  });
  it("the loc tables are paged by the backend", () => {
    const src = source("previews/loc.ts");
    expect(src).toMatch(/loc_?[Pp]age|locPage/);
  });
});
