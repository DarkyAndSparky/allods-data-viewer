// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { attachWorkDir, setWorkDir, workDir } from "./workdir";

describe("work folder shared with the command line", () => {
  beforeEach(() => localStorage.clear());

  it("takes the folder saved by adv, and passes a later choice on", async () => {
    const workDirSet = vi.fn().mockResolvedValue(undefined);
    await attachWorkDir({ workDirGet: async () => ({ dir: "D:\\out", source: "saved" }), workDirSet });
    expect(workDir()).toBe("D:\\out");
    setWorkDir("E:\\other");
    expect(workDirSet).toHaveBeenCalledWith("E:\\other");
  });

  it("writes an older Settings folder to the file when it has none", async () => {
    setWorkDir("/old");
    const workDirSet = vi.fn().mockResolvedValue(undefined);
    await attachWorkDir({ workDirGet: async () => ({ dir: "/exe/adv-output", source: "default" }), workDirSet });
    expect(workDirSet).toHaveBeenCalledWith("/old");
    expect(workDir()).toBe("/old");
  });

  it("keeps working when the backend fails", async () => {
    setWorkDir("/keep");
    await attachWorkDir({ workDirGet: async () => { throw new Error("x"); }, workDirSet: async () => undefined });
    expect(workDir()).toBe("/keep");
  });
});
