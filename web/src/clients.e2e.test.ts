// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { App } from "./app";
import { mockInvoke } from "./mock-backend";

/** The "Two clients" tab against the in-memory backend: both columns open a client of their own. */

const flush = async (): Promise<void> => {
  for (let i = 0; i < 12; i++) await new Promise((r) => setTimeout(r, 0));
};

async function openTab(): Promise<{ app: App; pane: HTMLElement }> {
  document.body.replaceChildren();
  const host = document.createElement("div");
  host.id = "app";
  document.body.append(host);
  const app = new App(host, mockInvoke(), ["en"], "/", null);
  app.mount();
  host.querySelector<HTMLButtonElement>('[data-tab="clients"]')?.click();
  const pane = host.querySelector<HTMLElement>(".clients") as HTMLElement;
  return { app, pane };
}

const button = (root: Element, text: string): HTMLButtonElement => {
  const b = [...root.querySelectorAll<HTMLButtonElement>("button")].find((x) => x.textContent?.startsWith(text));
  if (!b) throw new Error(`no button "${text}"`);
  return b;
};

async function openBoth(pane: HTMLElement): Promise<void> {
  for (const col of pane.querySelectorAll(".clients-col")) {
    const input = col.querySelector<HTMLInputElement>("input.path");
    if (input) input.value = "C:\\client";
    button(col, "Open").click();
  }
  await flush();
}

beforeEach(() => {
  localStorage.clear();
  URL.createObjectURL = () => "blob:mock";
  URL.revokeObjectURL = () => {};
});

describe("the Two clients tab", () => {
  it("is shown by its own tab, apart from the viewer", async () => {
    const { pane } = await openTab();
    expect(pane.hidden).toBe(false);
    expect(document.querySelector("main.split")?.hasAttribute("hidden")).toBe(true);
    expect(pane.querySelectorAll(".clients-col").length).toBe(2);
  });

  it("opens a client in each column and marks the differences", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    const cols = pane.querySelectorAll(".clients-col");
    for (const c of cols) expect(c.textContent).toContain("data");
    expect(pane.querySelector(".mk-differs")?.textContent).toContain("\u2260 +1 \u22120 ~2");
    expect(pane.querySelector(".mk-only_a")?.textContent).toContain("readme.txt");
    // "extra" is only in B: A shows it as a dimmed row.
    expect(cols[0]?.querySelector(".mk-ghost")?.textContent).toContain("extra");
    expect(pane.querySelector(".clients-stats")?.textContent).toContain("Identical: 0, differ: 1, only in A: 1, only in B: 1");
  });

  it("filters one column by what is only in the other client", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    const select = pane.querySelector<HTMLSelectElement>(".clients-col select");
    select!.value = "other";
    select!.dispatchEvent(new Event("change"));
    const rows = pane.querySelectorAll(".clients-col")[0]?.querySelectorAll(".paneb-row");
    expect(rows?.length).toBe(1);
    expect(rows?.[0]?.textContent).toContain("extra");
    // The filter and the view are module state kept between rebuilds: leave them as found.
    select!.value = "all";
    select!.dispatchEvent(new Event("change"));
  });

  it("shows the tree of differences with pages of files", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    button(pane, "Tree of differences").click();
    await flush();
    const panel = pane.querySelector<HTMLElement>(".clients-panel") as HTMLElement;
    expect(panel.hidden).toBe(false);
    expect(panel.textContent).toContain("Differing files: 1000");
    for (let i = 0; i < 4; i++) {
      for (const d of panel.querySelectorAll<HTMLDetailsElement>("details.dt-node")) {
        if (d.open) continue;
        d.open = true;
        d.dispatchEvent(new Event("toggle"));
      }
    }
    expect(panel.querySelectorAll(".dt-file").length).toBe(300);
    const more = button(panel, "Show more");
    expect(more.textContent).toContain("700 left");
    more.click();
    expect(panel.querySelectorAll(".dt-file").length).toBe(600);
  });

  it("checks the contents in portions", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    button(pane, "Check the contents").click();
    await flush();
    const panel = pane.querySelector<HTMLElement>(".clients-panel") as HTMLElement;
    expect(panel.textContent).toContain("Really different: 1");
    button(panel, "Check the next files").click();
    await flush();
    expect(panel.textContent).toContain("Really different: 2");
    expect([...panel.querySelectorAll("button")].some((b) => b.textContent?.startsWith("Check the next"))).toBe(false);
  });

  it("shows a big folder of the viewer a page at a time", async () => {
    document.body.replaceChildren();
    const host = document.createElement("div");
    document.body.append(host);
    const app = new App(host, mockInvoke(), ["en"], "/", null);
    app.mount();
    await app.open("Mock Game");
    await app.showFolder("big");
    await flush();
    expect(host.querySelectorAll(".folder-list li .node").length).toBe(300);
    const more = host.querySelector<HTMLButtonElement>(".folder-list .more-rows");
    expect(more?.textContent).toContain("700 left");
    more?.click();
    expect(host.querySelectorAll(".folder-list li .node").length).toBe(600);
  });

  it("shows the streams of a sound bank in the file view, with play buttons", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    const col = pane.querySelectorAll(".clients-col")[0] as HTMLElement;
    const row = [...col.querySelectorAll<HTMLElement>(".paneb-row")].find((r) => r.textContent?.includes("Interface.bsb"));
    row?.click();
    await flush();
    button(col, "File").click();
    const peek = col.querySelector(".paneb-peek") as HTMLElement;
    expect(peek.querySelectorAll(".stream").length).toBe(2);
    expect(peek.textContent).toContain("BagClose_1");
    expect(button(peek, "Play")).toBeTruthy();
    button(col, "Hierarchy").click();
  });

  it("Up from the file view returns to the hierarchy with the file marked", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    const col = pane.querySelectorAll(".clients-col")[0] as HTMLElement;
    [...col.querySelectorAll<HTMLElement>(".paneb-row")].find((r) => r.textContent?.includes("readme.txt"))?.click();
    await flush();
    button(col, "File").click();
    button(col, "Up").click();
    await flush();
    expect(button(col, "Hierarchy").classList.contains("on")).toBe(true);
    expect(col.querySelector(".paneb-row.selected")?.textContent).toContain("readme.txt");
  });

  it("Up from a folder marks the folder that was left", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    const col = pane.querySelectorAll(".clients-col")[0] as HTMLElement;
    [...col.querySelectorAll<HTMLElement>(".paneb-row")].find((r) => r.textContent?.includes("data"))?.click();
    await flush();
    button(col, "Up").click();
    await flush();
    expect(col.querySelector(".paneb-row.selected")?.textContent).toContain("data");
  });

  it("switches a column between the hierarchy and the file", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    const col = pane.querySelectorAll(".clients-col")[0] as HTMLElement;
    expect(button(col, "Hierarchy").classList.contains("on")).toBe(true);
    button(col, "File").click();
    expect(button(col, "File").classList.contains("on")).toBe(true);
    expect(button(col, "Hierarchy").classList.contains("on")).toBe(false);
    button(col, "Hierarchy").click();
    expect(button(col, "Hierarchy").classList.contains("on")).toBe(true);
  });

  it("searches in one client only", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    const col = pane.querySelectorAll(".clients-col")[0] as HTMLElement;
    const q = col.querySelector<HTMLInputElement>("input.search") as HTMLInputElement;
    q.value = "tex";
    q.dispatchEvent(new Event("input"));
    q.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
    await flush();
    expect(col.querySelector<HTMLElement>(".clients-results")?.hidden).toBe(false);
    expect(col.querySelector(".clients-results")?.textContent).toContain("tex_blue");
    const other = pane.querySelectorAll(".clients-col")[1]?.querySelector<HTMLElement>(".clients-results");
    expect(other === null || other?.hidden === true).toBe(true);
  });

  it("keeps the actions in a menu that closes after a click", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    const menus = pane.querySelectorAll<HTMLDetailsElement>("details.menu");
    expect(menus.length).toBe(2);
    menus[0]!.open = true;
    button(menus[0]!, "Copy the report").click();
    expect(menus[0]!.hasAttribute("open")).toBe(false);
  });

  it("keeps the thumbnails switch of each column separate", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    const cols = pane.querySelectorAll<HTMLElement>(".clients-col");
    const box = (c: HTMLElement): HTMLInputElement => c.querySelector<HTMLInputElement>(".col-bar input[type=checkbox]") as HTMLInputElement;
    box(cols[0]!).click();
    await flush();
    expect(cols[0]!.querySelector(".ctiles")).not.toBeNull();
    expect(cols[1]!.querySelector(".ctiles")).toBeNull();
    expect(box(cols[1]!).checked).toBe(false);
  });
});

describe("the remembered state of the tab", () => {
  it("is written when a client is opened and a filter is chosen", async () => {
    const { pane } = await openTab();
    await openBoth(pane);
    const pick = pane.querySelector<HTMLSelectElement>(".clients-col select");
    if (!pick) throw new Error("no filter");
    pick.value = "differs";
    pick.dispatchEvent(new Event("change"));
    const stored = JSON.parse(localStorage.getItem("clients.state") ?? "null") as { a: { root: string; filter: string } };
    expect(stored.a.root).not.toBe("");
    expect(stored.a.filter).toBe("differs");
    pick.value = "all";
    pick.dispatchEvent(new Event("change"));
  });

  it("is put back after a restart: the client is opened again and the filter comes back", async () => {
    localStorage.setItem("clients.state", JSON.stringify({ a: { root: "C:\\client", dir: "", chosen: "", filter: "same", view: "tree" }, b: { root: "", dir: "", chosen: "", filter: "all", view: "file" } }));
    vi.resetModules();
    const { App: Fresh } = await import("./app");
    const { mockInvoke: backend } = await import("./mock-backend");
    document.body.replaceChildren();
    const host = document.createElement("div");
    document.body.append(host);
    new Fresh(host, backend(), ["en"], "/", null).mount();
    host.querySelector<HTMLButtonElement>('[data-tab="clients"]')?.click();
    await flush();
    const cols = host.querySelectorAll<HTMLElement>(".clients-col");
    expect(cols[0]?.querySelector<HTMLSelectElement>("select")?.value).toBe("same");
    expect(cols[0]?.querySelector(".paneb-row, .ctile")).not.toBeNull();
    expect(cols[1]?.querySelector(".paneb-row, .ctile")).toBeNull();
  });
});
