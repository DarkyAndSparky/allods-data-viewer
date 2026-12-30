// @vitest-environment jsdom
import cliDoc from "../../docs/CLI.md?raw";
import { describe, expect, it } from "vitest";
import { ADV_COMMANDS, completeCommand, consolePanel, isRelativePath, resolveDir, splitArgs } from "./console";
import { t } from "./i18n";

describe("splitArgs", () => {
  it("splits on spaces and keeps quoted paths whole", () => {
    expect(splitArgs("doctor C:\\games\\allods")).toEqual(["doctor", "C:\\games\\allods"]);
    expect(splitArgs('list "C:\\My Games\\data.pak" --long')).toEqual(["list", "C:\\My Games\\data.pak", "--long"]);
    expect(splitArgs("search 'a b' x")).toEqual(["search", "a b", "x"]);
  });

  it("keeps an empty quoted argument and ignores extra spaces", () => {
    expect(splitArgs('  a   ""  b ')).toEqual(["a", "", "b"]);
    expect(splitArgs("")).toEqual([]);
  });
});

describe("completeCommand", () => {
  it("completes word by word and ignores a leading adv", () => {
    expect(completeCommand("ex")).toEqual(["export-all", "extract", "extract-all"]);
    expect(completeCommand("adv tex c")).toEqual(["tex convert", "tex convert-all"]);
    expect(completeCommand("doctor")).toEqual([]);
  });
});

describe("the command list", () => {
  it("names every command that docs/CLI.md has a heading for", () => {
    const doc: string = cliDoc;
    const names = new Set<string>();
    for (const m of doc.matchAll(/^#{2,3} `adv ([a-z-]+(?: [a-z-]+)?)/gm)) {
      const words = (m[1] ?? "").split(" ");
      const two = ["audio", "db", "loc", "tex", "geom", "hex", "manifest", "fs", "proc", "fx"].includes(words[0] ?? "");
      names.add(two ? words.join(" ") : (words[0] ?? ""));
    }
    for (const n of names) expect(ADV_COMMANDS as readonly string[], n).toContain(n);
  });
});

describe("the console panel", () => {
  it("runs a command, keeps the transcript and answers help locally", async () => {
    localStorage.clear();
    const calls: string[][] = [];
    const api = {
      cliConsole: (args: string[]) => {
        calls.push(args);
        return Promise.resolve({ code: 0, stdout: "all fine", stderr: "" });
      },
    } as unknown as Parameters<typeof consolePanel>[0];
    const box = consolePanel(api, (k) => t("en", k));
    const input = box.querySelector<HTMLInputElement>("input")!;
    const press = async (value: string): Promise<void> => {
      input.value = value;
      input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
      await new Promise((r) => setTimeout(r, 0));
    };
    await press('adv list "C:\\My Games\\x.pak"');
    expect(calls).toEqual([["list", "C:\\My Games\\x.pak"]]);
    expect(box.textContent).toContain("all fine");
    expect(box.textContent).toContain("exit 0");
    await press("help");
    expect(calls).toHaveLength(1);
    expect(box.textContent).toContain("adv doctor");
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp" }));
    expect(input.value).toBe("help");
  });
});

describe("stop waiting", () => {
  it("lets the person stop waiting for a slow command and drops its output", async () => {
    let finish: (v: { code: number; stdout: string; stderr: string }) => void = () => undefined;
    const api = {
      cliConsole: () => new Promise((r) => (finish = r as typeof finish)),
    } as unknown as Parameters<typeof consolePanel>[0];
    const box = consolePanel(api, (k) => t("en", k));
    const input = box.querySelector<HTMLInputElement>("input")!;
    const run = box.querySelector<HTMLButtonElement>(".tool-row .btn")!;
    const tick = (): Promise<void> => new Promise((r) => setTimeout(r, 0));
    input.value = "verify slow.pak";
    run.click();
    await tick();
    expect(run.textContent).toBe(t("en", "consoleStopWaiting"));
    run.click();
    await tick();
    expect(box.textContent).toContain(t("en", "consoleStopped"));
    expect(run.textContent).toBe(t("en", "toolRun"));
    finish({ code: 0, stdout: "late output", stderr: "" });
    await tick();
    expect(box.textContent).not.toContain("late output");
  });
});


describe("the working folder", () => {
  it("resolves folders like a shell, in the style of the path given", () => {
    expect(resolveDir("C:\\games", "allods\\data")).toBe("C:\\games\\allods\\data");
    expect(resolveDir("C:\\games\\allods", "..")).toBe("C:\\games");
    expect(resolveDir("C:\\games", "D:/x/./y/../z")).toBe("D:\\x\\z");
    expect(resolveDir("C:\\games", "C:")).toBe("C:\\");
    expect(resolveDir("/home/u", "../v/w")).toBe("/home/v/w");
    expect(resolveDir("", "/abs/dir")).toBe("/abs/dir");
  });

  it("treats only slashed or dotted arguments as relative paths", () => {
    expect(isRelativePath("data/x.pak")).toBe(true);
    expect(isRelativePath("..\\y")).toBe(true);
    expect(isRelativePath("--long")).toBe(false);
    expect(isRelativePath("list")).toBe(false);
    expect(isRelativePath("C:\\x")).toBe(false);
    expect(isRelativePath("/x")).toBe(false);
  });

  it("cd changes the prompt and relative paths of the next commands start from it", async () => {
    const calls: string[][] = [];
    const api = { cliConsole: (a: string[]) => (calls.push(a), Promise.resolve({ code: 0, stdout: "", stderr: "" })) } as unknown as Parameters<typeof consolePanel>[0];
    const box = consolePanel(api, (k) => t("en", k));
    const input = box.querySelector<HTMLInputElement>("input")!;
    const press = async (v: string): Promise<void> => {
      input.value = v;
      input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
      await new Promise((r) => setTimeout(r, 0));
    };
    await press("pwd");
    expect(box.textContent).toContain(t("en", "consolePwdNone"));
    await press("cd C:\\games");
    expect(box.querySelector(".console-prompt-text")?.textContent).toBe("C:\\games>");
    await press("list data\\x.pak --long");
    expect(calls).toEqual([["list", "C:\\games\\data\\x.pak", "--long"]]);
    expect(box.querySelector(".console-term .console-log")).not.toBeNull();
  });

  it('"?" after a command explains it and keeps the line; man works too; Tab completes', async () => {
    const calls: string[][] = [];
    const api = { cliConsole: (a: string[]) => (calls.push(a), Promise.resolve({ code: 0, stdout: "ENGINE", stderr: "" })) } as unknown as Parameters<typeof consolePanel>[0];
    const box = consolePanel(api, (k) => t("en", k));
    const input = box.querySelector<HTMLInputElement>("input")!;
    input.value = "list ";
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "?", cancelable: true }));
    await new Promise((r) => setTimeout(r, 0));
    expect(calls).toEqual([["list", "--help"]]);
    expect(input.value).toBe("list ");
    calls.length = 0;
    input.value = "man list";
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
    await new Promise((r) => setTimeout(r, 0));
    expect(calls).toEqual([["list", "--help"]]);
    expect(box.textContent).toContain("adv list <PAK>");
    input.value = "doc";
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", cancelable: true }));
    expect(input.value).toBe("doctor ");
  });

  it("Tab on a path asks the disk for folders and archives", async () => {
    const asked: string[] = [];
    const api = { completePath: (p: string) => (asked.push(p), Promise.resolve(p === "C:\\games\\al" ? ["C:\\games\\allods\\", "C:\\games\\allods2\\"] : ["C:\\games\\allods\\"])) } as unknown as Parameters<typeof consolePanel>[0];
    const box = consolePanel(api, (k) => t("en", k));
    const input = box.querySelector<HTMLInputElement>("input")!;
    input.value = "cd C:\\games\\al";
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", cancelable: true }));
    await new Promise((r) => setTimeout(r, 0));
    expect(asked).toEqual(["C:\\games\\al"]);
    expect(input.value).toBe("cd C:\\games\\allods");
    expect(box.textContent).toContain("allods2");
  });

  it("Tab after --entry completes names inside the archive typed earlier in the line", async () => {
    const asked: [string, string][] = [];
    const api = { completeEntry: (a: string, p: string) => (asked.push([a, p]), Promise.resolve(p === "ch" ? ["Characters/a.bin", "Characters/b.bin"] : [])) } as unknown as Parameters<typeof consolePanel>[0];
    const box = consolePanel(api, (k) => t("en", k));
    const input = box.querySelector<HTMLInputElement>("input")!;
    input.value = "hex template C:\\g\\T.pak --entry ch";
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Tab", cancelable: true }));
    await new Promise((r) => setTimeout(r, 0));
    expect(asked).toEqual([["C:\\g\\T.pak", "ch"]]);
    expect(input.value).toBe("hex template C:\\g\\T.pak --entry Characters/");
    expect(box.textContent).toContain("b.bin");
  });
});
