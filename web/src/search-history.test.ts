// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { highlight, rememberSearch, searchHistory } from "./search-history";

describe("search history", () => {
  beforeEach(() => localStorage.clear());
  it("moves a repeated search to the front and keeps 15", () => {
    for (let i = 0; i < 20; i++) rememberSearch(`query ${i}`);
    rememberSearch("query 10");
    const l = searchHistory();
    expect(l).toHaveLength(15);
    expect(l[0]).toBe("query 10");
    expect(l.filter((x) => x === "query 10")).toHaveLength(1);
  });
  it("skips one letter searches and damaged storage", () => {
    rememberSearch("a");
    expect(searchHistory()).toEqual([]);
    localStorage.setItem("adv.searchHistory", "[1,\"x\"]");
    expect(searchHistory()).toEqual(["x"]);
    localStorage.setItem("adv.searchHistory", "nope");
    expect(searchHistory()).toEqual([]);
  });
});

describe("highlight", () => {
  it("wraps the first match case-insensitively", () => {
    const parts = highlight("Ship_Hull.bin", "hull");
    expect(parts[0]).toBe("Ship_");
    expect((parts[1] as HTMLElement).tagName).toBe("MARK");
    expect((parts[1] as HTMLElement).textContent).toBe("Hull");
    expect(parts[2]).toBe(".bin");
  });
  it("returns the text when nothing matches", () => {
    expect(highlight("abc", "z")).toEqual(["abc"]);
    expect(highlight("abc", "")).toEqual(["abc"]);
  });
});
