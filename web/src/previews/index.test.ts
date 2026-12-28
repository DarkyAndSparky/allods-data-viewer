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
    blobUrl: () => "blob:test",
    showError: vi.fn(),
    showFolder: vi.fn(async () => undefined),
  } as unknown as Ui;
}

describe("full-size HEX preview mode", () => {
  it("opens every file in Preview first, binary ones included; HEX only on request", async () => {
    const ui = makeUi({ kind: "binary", len: 20 * 1024 * 1024, hex: "" });

    await selectPreview(ui, "Data/large.bin");

    const button = ui.view.querySelector<HTMLButtonElement>(".preview-hex-toggle");
    expect(button?.getAttribute("aria-pressed")).toBe("false");
    expect(ui.view.querySelector(".adv-hex-workspace")).toBeNull();
    button?.click();
    await vi.waitFor(() => expect(ui.view.querySelector(".preview-content > .adv-hex-workspace")).not.toBeNull());
    expect(button?.getAttribute("aria-pressed")).toBe("true");
  });

  it("SVG: Source hides the picture and shows the text, Picture brings it back", async () => {
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>';
    const ui = makeUi({ kind: "svg", svg, source: svg, removed: 0, removed_names: [] } as Preview);
    await selectPreview(ui, "a.svg");
    const frame = ui.view.querySelector<HTMLElement>(".svg-wrap");
    const text = ui.view.querySelector<HTMLElement>(".textfind-wrap");
    expect(frame?.hidden).toBe(false);
    expect(text?.hidden).toBe(true);
    const [picture, source] = [...ui.view.querySelectorAll<HTMLButtonElement>(".preview-content .toolbar .btn")];
    source?.click();
    expect(frame?.hidden).toBe(true);
    expect(text?.hidden).toBe(false);
    picture?.click();
    expect(frame?.hidden).toBe(false);
    expect(text?.hidden).toBe(true);
  });

  it("SVG: Ctrl + wheel zooms the picture", async () => {
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"/>';
    const ui = makeUi({ kind: "svg", svg, source: svg, removed: 0, removed_names: [] } as Preview);
    await selectPreview(ui, "a.svg");
    const frame = ui.view.querySelector<HTMLElement>(".svg-wrap");
    const img = frame?.querySelector<HTMLImageElement>("img");
    expect(img?.style.width).toBe("");
    const event = new WheelEvent("wheel", { ctrlKey: true, deltaY: -100, cancelable: true, bubbles: true });
    frame?.dispatchEvent(event);
    expect(event.defaultPrevented).toBe(true);
    expect(img?.style.width).not.toBe("");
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
