// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { openFolders, rememberFolder } from "./tree-open";

describe("open folders of the tree", () => {
  beforeEach(() => localStorage.clear());

  it("keeps the folders that are open, per opened root", () => {
    rememberFolder("C:/game", "bin", true);
    rememberFolder("C:/game", "bin/x", true);
    rememberFolder("D:/other", "z", true);
    rememberFolder("C:/game", "bin", false);
    expect([...openFolders("C:/game")]).toEqual(["bin/x"]);
    expect([...openFolders("D:/other")]).toEqual(["z"]);
  });

  it("survives broken storage and caps the list", () => {
    localStorage.setItem("tree.open.r", "{not json");
    expect(openFolders("r").size).toBe(0);
    for (let i = 0; i < 400; i++) rememberFolder("r", `f${i}`, true);
    expect(openFolders("r").size).toBe(300);
    expect(openFolders("r").has("f399")).toBe(true);
  });
});
