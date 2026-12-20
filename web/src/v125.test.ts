// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { neighbour, stepFile } from "./stepping";
import { doctorHint, statusHelp } from "./doctor-hints";
import { copyPng } from "./snapshot-copy";
import { showQuickOpen } from "./quick-open";

describe("neighbour", () => {
  const names = ["a", "b", "c"];
  it("steps and stays on the ends", () => {
    expect(neighbour(names, "b", 1)).toBe("c");
    expect(neighbour(names, "b", -1)).toBe("a");
    expect(neighbour(names, "c", 1)).toBe("c");
    expect(neighbour(names, "a", -1)).toBe("a");
    expect(neighbour(names, "zzz", 1)).toBeNull();
  });
  it("opens the next file of the folder, skipping folders", async () => {
    const opened: string[] = [];
    const api = { listDir: async () => [{ name: "x.bin", is_dir: false }, { name: "sub", is_dir: true }, { name: "y.bin", is_dir: false }] };
    await stepFile({ api, selected: "d/x.bin", select: async (p: string) => void opened.push(p) } as never, 1);
    expect(opened).toEqual(["d/y.bin"]);
  });
});

describe("doctor hints", () => {
  it("explains only what is not ok", () => {
    expect(doctorHint("vgmstream", "warn")).toBe("hintVgmstream");
    expect(doctorHint("vgmstream", "ok")).toBeNull();
    expect(doctorHint("something-new", "warn")).toBeNull();
    expect(statusHelp("warn")).toBe("statusWarnHelp");
  });
});

describe("copyPng", () => {
  it("refuses an empty picture", async () => {
    expect(await copyPng(new Uint8Array())).toBe(false);
  });
});

describe("quick open", () => {
  it("finds names and opens a folder hit", async () => {
    const host = document.createElement("div");
    document.body.append(host);
    HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) { this.setAttribute("open", ""); };
    HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) { this.removeAttribute("open"); };
    const folders: string[] = [];
    showQuickOpen({ host, tr: (k: string) => k, api: { search: async () => ["Packs/A.pak/", "Packs/a.txt"] }, select: async () => {}, showFolder: async (p: string) => void folders.push(p) } as never);
    const input = host.querySelector("input") as HTMLInputElement;
    input.value = "a";
    input.dispatchEvent(new Event("input"));
    await new Promise((r) => setTimeout(r, 300));
    const buttons = host.querySelectorAll("button");
    expect(buttons.length).toBe(2);
    (buttons[0] as HTMLButtonElement).click();
    expect(folders).toEqual(["Packs/A.pak"]);
  });
});
