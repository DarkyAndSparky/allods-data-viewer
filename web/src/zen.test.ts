// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { panelState, setPanels } from "./layout";

describe("viewer-only mode", () => {
  beforeEach(() => localStorage.clear());
  it("toggles the zen class and the remembered state", () => {
    const host = document.createElement("div");
    host.innerHTML = '<header class="topbar"></header><main class="split"></main>';
    setPanels(host, (k) => k, { zen: true });
    expect(host.querySelector("main")?.classList.contains("zen")).toBe(true);
    expect(panelState().zen).toBe(true);
    setPanels(host, (k) => k, { zen: false });
    expect(host.querySelector("main")?.classList.contains("zen")).toBe(false);
  });
  it("hides the header only while a button to bring it back exists", () => {
    const host = document.createElement("div");
    host.innerHTML = '<header class="topbar"></header><main class="split"></main>';
    setPanels(host, (k) => k, { header: true });
    expect(host.querySelector<HTMLElement>("header")?.hidden).toBe(false);
    host.querySelector("main")!.innerHTML = '<span class="navcluster"></span>';
    setPanels(host, (k) => k, { header: true });
    expect(host.querySelector<HTMLElement>("header")?.hidden).toBe(true);
  });
});
