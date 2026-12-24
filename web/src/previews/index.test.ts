// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import type { Api, Preview } from "../api";
import type { Ui } from "../ctx";
import { selectPreview } from "./index";

function makeUi(preview: Preview): Ui {
  const host = document.createElement("div");
  host.innerHTML = '<header class="topbar"></header><main class="split"><button class="split-toggle"></button></main>';
  const view = document.createElement("div");
  const api = {
    preview: vi.fn(async () => preview),
    readBinaryWindow: vi.fn(async (_path: string, offset: number, length: number) => ({
      offset,
      total_size: 20 * 1024 * 1024,
      bytes: Array.from({ length: Math.min(length, 128) }, (_, index) => (offset + index) & 0xff),
    })),
  } as unknown as Api;

  return {
    host,
    view,
    api,
    dialogs: null,
    lang: "en",
    kinds: new Map(),
    folderView: null,
    selected: "",
    previewSeq: 0,
    folderHistory: [],
    folderPos: -1,
    notice: document.createElement("div"),
    tr: (key: string) => key,
    clearError: () => undefined,
    stopAudio: () => undefined,
    closeViewer: () => undefined,
    revoke: () => undefined,
    showError: vi.fn(),
    showFolder: vi.fn(async () => undefined),
  } as unknown as Ui;
}

describe("full-size HEX preview mode", () => {
  it("opens binary resources directly in the central HEX workspace", async () => {
    const ui = makeUi({ kind: "binary", len: 20 * 1024 * 1024, hex: "" });

    await selectPreview(ui, "Data/large.bin");

    const button = ui.view.querySelector<HTMLButtonElement>(".preview-hex-toggle");
    const workspace = ui.view.querySelector(".preview-content > .adv-hex-workspace");
    expect(button?.textContent).toBe("HEX");
    expect(button?.getAttribute("aria-pressed")).toBe("true");
    expect(workspace).not.toBeNull();
    expect(ui.view.querySelector(".adv-hex-section")).toBeNull();
  });

  it("switches a normal preview to HEX and back without losing the preview body", async () => {
    const ui = makeUi({ kind: "text", text: "Readable preview", truncated: false });

    await selectPreview(ui, "Data/readme.txt");

    const button = ui.view.querySelector<HTMLButtonElement>(".preview-hex-toggle");
    const content = ui.view.querySelector<HTMLElement>(".preview-content");
    expect(button?.getAttribute("aria-pressed")).toBe("false");
    expect(content?.textContent).toContain("Readable preview");

    button?.click();
    expect(button?.getAttribute("aria-pressed")).toBe("true");
    expect(content?.querySelector(".adv-hex-workspace")).not.toBeNull();

    button?.click();
    expect(button?.getAttribute("aria-pressed")).toBe("false");
    expect(content?.textContent).toContain("Readable preview");
  });
});
