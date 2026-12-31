// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "./app";
import { mockInvoke } from "./mock-backend";

/**
 * End-to-end tests of the window against the in-memory backend (the pattern comes from
 * Duplicati's playwright page tests): mount the real `App`, click through it, assert on the
 * visible DOM. `jsdom` covers the DOM; three.js is stubbed by `get_mesh` returning nothing,
 * and the model pane reports the missing WebGL politely.
 */

/** Mounts a fresh viewer with the mock backend and opens the mock game folder. */
async function openApp(): Promise<App> {
  document.body.replaceChildren();
  const host = document.createElement("div");
  host.id = "app";
  document.body.append(host);
  const app = new App(host, mockInvoke(), ["en"], "/", null);
  app.mount();
  await app.open("Mock Game");
  return app;
}

beforeEach(() => {
  localStorage.clear();
  // vitest patches URL.createObjectURL, and that patch cannot read the bytes of a jsdom 31
  // Blob; the app only needs a string it can put into img.src, so replace it outright.
  URL.createObjectURL = () => "blob:mock";
  URL.revokeObjectURL = () => {};
});

describe("the viewer window", () => {
  it("restores the saved high-contrast theme on startup", () => {
    localStorage.setItem("theme", "contrast");
    document.documentElement.dataset.theme = "dark";
    const host = document.createElement("div");
    host.id = "app";
    document.body.replaceChildren(host);
    const app = new App(host, mockInvoke(), ["en"], "/", null);
    app.mount();
    expect(document.documentElement.dataset.theme).toBe("contrast");
  });

  it("shows the tree of the opened folder and the census in the status bar", async () => {
    const app = await openApp();
    const tree = app.tree.textContent ?? "";
    expect(tree).toContain("data");
    await vi_flush();
    // The census fills the status bar with per-kind counters.
    const stats = (app.stats.textContent ?? "") + "";
    expect(stats).toContain("7.0.00.76");
    expect(document.querySelectorAll(".chip").length).toBeGreaterThan(3);
  });

  it("selects a texture and shows the info panel with the export buttons", async () => {
    const app = await openApp();
    await vi_flush();
    const btn = app.tree.querySelector<HTMLButtonElement>('button.node.file[title="tex_blue.(Texture).bin"]');
    expect(btn).toBeTruthy();
    btn!.click();
    await vi_flush();
    const panel = app.view.querySelector(".infopanel");
    expect(panel, "the info panel is in the view").toBeTruthy();
    expect(panel!.querySelector(".file-title")?.textContent).toBe("tex_blue.(Texture).bin");
    const buttons = [...app.view.querySelectorAll(".preview-actions button")].map((b) => b.textContent);
    expect(buttons.some((t) => t?.includes("PNG"))).toBe(true);
    expect(buttons.some((t) => t?.includes("file"))).toBe(true);
    // The picture pane reports the size and format of the texture.
    expect(app.view.textContent).toContain("128");
  });

  it("runs a search and lists the hit in the results pane", async () => {
    const app = await openApp();
    await vi_flush();
    const input = app.host.querySelector<HTMLInputElement>("input.search");
    expect(input).toBeTruthy();
    input!.value = "tex";
    await app.runSearch("tex");
    await vi_flush();
    const hits = app.results.querySelectorAll(".node.file");
    expect(hits.length).toBe(1);
    expect(app.results.textContent).toContain("tex_blue");
  });

  it("switches to the tools tab and back", async () => {
    const app = await openApp();
    await vi_flush();
    const tools = [...app.host.querySelectorAll<HTMLButtonElement>(".tab")].find((b) => b.textContent === "Tools");
    tools!.click();
    expect(app.host.querySelector("main.split")?.hasAttribute("hidden")).toBe(true);
    expect(app.host.querySelector(".tools")?.hasAttribute("hidden")).toBe(false);
    // "Pack a folder into a new .pak" is wired: it must show only once, as the real job panel,
    // not also as a disabled scaffold row underneath it (the scaffold still lists tools that
    // are not wired yet, such as the texture converter).
    const packLabel = "Pack a folder into a new .pak";
    expect([...app.host.querySelectorAll(".tools summary")].filter((s) => s.firstElementChild?.textContent === packLabel).length).toBe(1);
    expect(app.host.querySelector(".tools")?.textContent).toContain("adv tex convert");
    const viewer = [...app.host.querySelectorAll<HTMLButtonElement>(".tab")].find((b) => b.textContent === "Viewer");
    viewer!.click();
    expect(app.host.querySelector("main.split")?.hasAttribute("hidden")).toBe(false);
  });

  it("selects a sound bank and lists its streams with play and save buttons", async () => {
    const app = await openApp();
    await vi_flush();
    const btn = app.tree.querySelector<HTMLButtonElement>('button.node.file[title="Interface.bsb"]');
    btn!.click();
    await vi_flush();
    expect(app.view.textContent).toContain("BagClose_1");
    expect(app.view.textContent).toContain("ButtonPress");
    expect(app.view.querySelectorAll(".stream").length).toBe(2);
  });

  it("opens a sound bank in the tree like a folder: its streams are the children", async () => {
    const app = await openApp();
    await vi_flush();
    const btn = app.tree.querySelector<HTMLButtonElement>('button.node.file[title="Interface.bsb"]')!;
    expect(btn.getAttribute("aria-expanded")).toBe("false");
    btn.querySelector<HTMLElement>(".twisty")!.click();
    await vi_flush();
    expect(btn.getAttribute("aria-expanded")).toBe("true");
    const streams = btn.parentElement!.querySelectorAll(".stream-node");
    expect(streams.length).toBe(2);
    expect(streams[0]?.textContent).toContain("BagClose_1");
    expect(app.view.querySelectorAll(".stream").length).toBe(0);
    btn.querySelector<HTMLElement>(".twisty")!.click();
    expect(btn.getAttribute("aria-expanded")).toBe("false");
  });

  it("opens an event bank (.bev) in the tree: banks and names are listed as its parts", async () => {
    const app = await openApp();
    await vi_flush();
    const btn = app.tree.querySelector<HTMLButtonElement>('button.node.file[title="Sounds.bev"]')!;
    btn.querySelector<HTMLElement>(".twisty")!.click();
    await vi_flush();
    const parts = btn.parentElement!.querySelectorAll(".bev-part");
    expect([...parts].map((x) => x.textContent)).toEqual(["BankA", "BankB", "Evt1"]);
    expect(btn.parentElement!.textContent).toContain("(2)");
  });

  it("runs the diagnostics on the Tools tab and lists the checks", async () => {
    const app = await openApp();
    await vi_flush();
    const tools = [...app.host.querySelectorAll<HTMLButtonElement>(".tab")].find((b) => b.textContent === "Tools");
    tools!.click();
    const run = [...app.host.querySelectorAll<HTMLButtonElement>("section.tools .btn")].find((b) =>
      b.textContent === "Run diagnostics",
    );
    expect(run, "the diagnostics run button is wired").toBeTruthy();
    run!.disabled = false;
    run!.click();
    await vi_flush();
    const report = app.host.querySelectorAll(".doctor-report .tool-row");
    expect(report.length).toBe(4);
    expect([...app.host.querySelectorAll(".doctor-report")].some((r) => r.textContent?.includes("7.0.00.76"))).toBe(true);
    expect(app.host.querySelector(".doctor-warn")).toBeTruthy();
  });

  it("runs the unpack and verify tools with progress panels", async () => {
    const app = await openApp();
    await vi_flush();
    const tools = [...app.host.querySelectorAll<HTMLButtonElement>(".tab")].find((b) => b.textContent === "Tools");
    tools!.click();
    const input = (label: string): HTMLInputElement | null =>
      app.host.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`);
    const pak = input("The .pak file");
    const out = input("New output folder");
    expect(pak && out, "the unpack inputs are there").toBeTruthy();
    pak!.value = "Mock/SFX_Interface.pak";
    out!.value = "Mock/out";
    const run = [...app.host.querySelectorAll<HTMLButtonElement>("section.tools .btn")].find(
      (b) => b.textContent === "Run",
    );
    expect(run).toBeTruthy();
    run!.click();
    await vi_flush();
    const reports = app.host.querySelectorAll(".doctor-report");
    const text = [...reports].map((r) => r.textContent ?? "").join("\n");
    expect(text).toContain("Entries: 5, not written: 0");
  });

  it("runs adv commands in the console panel", async () => {
    const app = await openApp();
    await vi_flush();
    const tools = [...app.host.querySelectorAll<HTMLButtonElement>(".tab")].find((b) => b.textContent === "Tools");
    tools!.click();
    const input = app.host.querySelector<HTMLInputElement>(
      'input[aria-label="adv console"]',
    );
    expect(input, "the console input is there").toBeTruthy();
    input!.value = "doctor Mock Game";
    input!.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
    await vi_flush();
    const outs = app.host.querySelectorAll(".console-log");
    const text = [...outs].map((o) => o.textContent ?? "").join("\n");
    expect(text).toContain("exit 0");
    expect(text).toContain("Mock Game opens as game data");
  });

  it("applies and remembers the chosen colour theme", async () => {
    const app = await openApp();
    await vi_flush();
    const sel = [...app.host.querySelectorAll<HTMLSelectElement>("select")].find((s) =>
      s.getAttribute("aria-label") === "Colour theme",
    );
    expect(sel, "the theme select is in the header").toBeTruthy();
    sel!.value = "light";
    sel!.dispatchEvent(new Event("change"));
    expect(document.documentElement.dataset.theme).toBe("light");
    expect(localStorage.getItem("theme")).toBe("light");
  });
});

/** Lets every pending promise settle before the next assertion. */
async function vi_flush(): Promise<void> {
  for (let i = 0; i < 10; i++) await new Promise((r) => setTimeout(r, 0));
}
