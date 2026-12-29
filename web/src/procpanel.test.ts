// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { parseModuleNames, parseProcs, showProcPanel } from "./procpanel";

describe("process memory window", () => {
  beforeEach(() => {
    document.body.replaceChildren();
    HTMLDialogElement.prototype.showModal ||= function (this: HTMLDialogElement) { this.open = true; };
    HTMLDialogElement.prototype.close ||= function (this: HTMLDialogElement) { this.open = false; this.dispatchEvent(new Event("close")); };
  });

  it("parses the tab-separated output", () => {
    expect(parseProcs("12\tgame.exe\n\n7\tinit\n")).toEqual([{ pid: "12", name: "game.exe" }, { pid: "7", name: "init" }]);
    expect(parseModuleNames("0x1\t0x2\tgame.exe\tC:\\g\\game.exe\n")).toEqual(["game.exe"]);
  });

  it("lists, picks a process and runs read-only commands through the console engine", async () => {
    const calls: string[][] = [];
    const cliConsole = vi.fn((a: string[]) => {
      calls.push(a);
      const out = a[1] === "list" ? "42\tgame.exe\n" : a[1] === "modules" ? "0x1\t0x2\tgame.exe\t\n" : "RESULT";
      return Promise.resolve({ code: 0, stdout: out, stderr: "" });
    });
    showProcPanel({ host: document.body, tr: ((k: string) => k) as never, api: { cliConsole } as never });
    await new Promise((r) => setTimeout(r, 5));
    document.querySelector<HTMLButtonElement>(".proc-list button")!.click();
    await new Promise((r) => setTimeout(r, 5));
    const buttons = [...document.querySelectorAll<HTMLButtonElement>(".prop-form .btn")];
    buttons.find((b) => b.textContent === "procStack")!.click();
    await new Promise((r) => setTimeout(r, 5));
    expect(calls).toContainEqual(["proc", "stack", "42"]);
    expect(document.querySelector(".proc-out")!.textContent).toBe("RESULT");
    buttons.find((b) => b.textContent === "procDump")!.click();
    await new Promise((r) => setTimeout(r, 5));
    expect(calls).toContainEqual(["proc", "dump", "42", "--all"]);
    expect(calls.every((c) => c[0] === "proc")).toBe(true);
  });

  it("shows the reason when the system cannot read processes", async () => {
    const cliConsole = vi.fn().mockResolvedValue({ code: 1, stdout: "", stderr: "not available on this system" });
    showProcPanel({ host: document.body, tr: ((k: string) => k) as never, api: { cliConsole } as never });
    await new Promise((r) => setTimeout(r, 5));
    expect(document.body.textContent).toContain("not available on this system");
  });
});
