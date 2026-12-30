import { describe, expect, it } from "vitest";
import { ADV_COMMANDS, ADV_USAGE, commandOf, completeLine, helpFor } from "./console-help";
import { splitArgs } from "./console";

const labels = { examples: "Examples", none: "No such command" };

describe("help in the style of a router", () => {
  it("has a usage line and an example for every command", () => {
    for (const c of ADV_COMMANDS) {
      const u = ADV_USAGE[c];
      expect(u.usage.startsWith(c), c).toBe(true);
      expect(u.examples.length, c).toBeGreaterThan(0);
      expect(u.examples.every((e) => e.startsWith(c)), c).toBe(true);
    }
  });

  it("explains a command: the engine's help, the usage and examples", async () => {
    const asked: string[][] = [];
    const out = await helpFor("version-diff", splitArgs, (a) => (asked.push(a), Promise.resolve("ENGINE HELP")), labels);
    expect(asked).toEqual([["version-diff", "--help"]]);
    expect(out).toContain("ENGINE HELP");
    expect(out).toContain("adv version-diff <A> <B>");
    expect(out).toContain("Examples:");
    expect(out).toContain("  adv version-diff ");
  });

  it("knows two-word commands and ignores a leading adv", async () => {
    expect(commandOf(["audio", "list", "x"])).toBe("audio list");
    const out = await helpFor("adv audio export", splitArgs, () => Promise.resolve(""), labels);
    expect(out).toContain("adv audio export <FILE> -o <DIR>");
  });

  it("lists what continues a part of a command, and everything for nothing", async () => {
    const part = await helpFor("audio", splitArgs, () => Promise.resolve(""), labels);
    expect(part.split("\n").length).toBe(4);
    expect((await helpFor("", splitArgs, () => Promise.resolve(""), labels)).split("\n").length).toBe(ADV_COMMANDS.length);
    expect(await helpFor("nonsense", splitArgs, () => Promise.resolve(""), labels)).toBe("No such command: nonsense");
  });
});

describe("Tab completion", () => {
  it("completes commands and the words of two-word commands", () => {
    expect(completeLine("doc", []).line).toBe("doctor ");
    expect(completeLine("audio ", []).options).toEqual(["export", "list", "scan", "wave"]);
    expect(completeLine("audio l", []).line).toBe("audio list ");
    expect(completeLine("adv tex c", []).line).toBe("adv tex convert");
    expect(completeLine("ext", []).line).toBe("extract");
  });

  it("completes the options of a command", () => {
    expect(completeLine("list T.pak --so", []).line).toBe("list T.pak --sort ");
    expect(completeLine("list T.pak --", []).options).toContain("--long");
  });

  it("completes known paths, quoting those with spaces", () => {
    const places = ["C:\\Games\\Allods", "C:\\My Games\\Allods", "D:\\x"];
    expect(completeLine("cd D", places).line).toBe("cd D:\\x ");
    expect(completeLine("doctor C:\\My", places).line).toBe('doctor "C:\\My Games\\Allods" ');
    expect(completeLine("cd C:", places).options.length).toBe(2);
  });
});

describe("shell words", () => {
  it("maps Linux and Windows names to adv fs", async () => {
    const { shellArgs } = await import("./console-help");
    expect(shellArgs(["dir"], "C:\\g")).toEqual(["fs", "ls", "C:\\g"]);
    expect(shellArgs(["ls", "-l", "x"], "")).toEqual(["fs", "ls", "x"]);
    expect(shellArgs(["copy", "a", "b", "/y"], "")).toEqual(["fs", "cp", "a", "b", "--overwrite"]);
    expect(shellArgs(["ren", "a", "b"], "")).toEqual(["fs", "mv", "a", "b"]);
    expect(shellArgs(["doctor"], "")).toBeUndefined();
  });
});
