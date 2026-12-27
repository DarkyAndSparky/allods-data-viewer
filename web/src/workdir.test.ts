// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { inWorkDir, setWorkDir, workDir } from "./workdir";

describe("work folder", () => {
  beforeEach(() => localStorage.clear());

  it("is empty until chosen and joins names with the separator of the folder", () => {
    expect(workDir()).toBe("");
    expect(inWorkDir("a.png")).toBe("a.png");
    setWorkDir("C:\\Work");
    expect(inWorkDir("a.png")).toBe("C:\\Work\\a.png");
    setWorkDir("/home/me/work/");
    expect(inWorkDir("a.png")).toBe("/home/me/work/a.png");
    setWorkDir("/home/me/work");
    expect(inWorkDir("a.png")).toBe("/home/me/work/a.png");
  });
});
