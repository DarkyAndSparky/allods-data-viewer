// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { App } from "./app";
import { mockInvoke } from "./mock-backend";
import { bindings, setBinding } from "./keymap";
import { showSettings } from "./settings";
import { t } from "./i18n";
import { wireShortcuts } from "./shortcuts";

const flush = async (): Promise<void> => {
  for (let i = 0; i < 12; i++) await new Promise((r) => setTimeout(r, 0));
};

async function mount(): Promise<HTMLElement> {
  document.body.replaceChildren();
  const host = document.createElement("div");
  document.body.append(host);
  const app = new App(host, mockInvoke(), ["en"], "/", null);
  app.mount();
  wireShortcuts(app);
  return host;
}

beforeEach(() => {
  localStorage.clear();
  HTMLDialogElement.prototype.showModal = function showModal(this: HTMLDialogElement) { this.setAttribute("open", ""); };
  document.querySelectorAll(".ctxmenu").forEach((m) => m.remove());
});

describe("the path box", () => {
  it("is shown on the viewer tab only, and Ctrl+L brings the person back to it", async () => {
    const host = await mount();
    const box = host.querySelector(".pathbox") as HTMLElement;
    expect(box.hasAttribute("hidden")).toBe(false);
    host.querySelector<HTMLButtonElement>('[data-tab="tools"]')?.click();
    expect(box.hasAttribute("hidden")).toBe(true);
    host.querySelector<HTMLButtonElement>('[data-tab="clients"]')?.click();
    expect(box.hasAttribute("hidden")).toBe(true);
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "l", ctrlKey: true, bubbles: true }));
    expect(box.hasAttribute("hidden")).toBe(false);
    expect(host.querySelector('.tab[data-tab="view"]')?.classList.contains("active")).toBe(true);
  });
});

describe("remapped keys act", () => {
  it("the new key runs the action and the old one no longer does", async () => {
    const host = await mount();
    const search = host.querySelector<HTMLInputElement>("input.search") as HTMLInputElement;
    setBinding("search", ["Ctrl+K"]);
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "f", ctrlKey: true, bubbles: true }));
    expect(document.activeElement).not.toBe(search);
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "k", ctrlKey: true, bubbles: true }));
    expect(document.activeElement).toBe(search);
  });
});

describe("the keys in the settings", () => {
  const open = (host: HTMLElement): HTMLElement => {
    showSettings({ host, tr: (k) => t("en", k), notice: document.createElement("div"), lang: "en", relanguage: () => undefined });
    return host.querySelector("dialog.settings") as HTMLElement;
  };
  const row = (d: HTMLElement, id: string): HTMLElement => d.querySelector(`.key-row[data-action="${id}"]`) as HTMLElement;
  const click = (el: HTMLElement, label: string): void => [...el.querySelectorAll("button")].find((b) => b.textContent === label)?.click();

  it("sets a key by pressing it, and shows a clash instead of taking the key", async () => {
    const host = await mount();
    const d = open(host);
    expect(row(d, "mute").textContent).toContain("M");
    click(row(d, "mute"), "Set");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "n", bubbles: true, cancelable: true }));
    expect(bindings().mute).toEqual(["N"]);
    expect(row(d, "mute").querySelector("kbd")?.textContent).toBe("N");
    click(row(d, "mute"), "Set");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "p", ctrlKey: true, bubbles: true, cancelable: true }));
    expect(bindings().mute).toEqual(["N"]);
  });

  it("adds a second key, cancels with Escape and resets", async () => {
    const host = await mount();
    const d = open(host);
    click(row(d, "mute"), "Add");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
    expect(bindings().mute).toEqual(["M"]);
    click(row(d, "mute"), "Add");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "n", bubbles: true, cancelable: true }));
    expect(bindings().mute).toEqual(["M", "N"]);
    click(row(d, "mute"), "Default");
    expect(bindings().mute).toEqual(["M"]);
    click(row(d, "mute"), "Set");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "n", bubbles: true, cancelable: true }));
    click(d, "Reset all keys");
    expect(bindings().mute).toEqual(["M"]);
  });
});

describe("context menus", () => {
  it("open on a right click in the tree, with Save as for a file but not for a folder, and close with Escape", async () => {
    const host = await mount();
    host.querySelector<HTMLButtonElement>('[data-act="folder"]');
    const input = host.querySelector<HTMLInputElement>("#path") as HTMLInputElement;
    input.value = "C:\\client";
    input.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));
    await flush();
    const nodes = [...host.querySelectorAll<HTMLElement>(".tree .node")];
    const folder = nodes.find((n) => n.classList.contains("dir")) as HTMLElement;
    const file = nodes.find((n) => n.classList.contains("file")) as HTMLElement;
    expect(folder && file).toBeTruthy();
    folder.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true, clientX: 10, clientY: 10 }));
    let items = [...document.querySelectorAll(".ctxmenu .ctx-item")].map((i) => i.textContent);
    expect(items).toContain("Open");
    expect(items).not.toContain("Save as…");
    document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    expect(document.querySelector(".ctxmenu")).toBeNull();
    file.dispatchEvent(new KeyboardEvent("keydown", { key: "ContextMenu", bubbles: true, cancelable: true }));
    items = [...document.querySelectorAll(".ctxmenu .ctx-item")].map((i) => i.textContent);
    expect(items).toContain("Save as…");
    expect(items).toContain("Copy the path");
  });
});
