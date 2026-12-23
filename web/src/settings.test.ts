// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { FORGETTABLE, forget, showSettings } from "./settings";
import { PAGE_SIZE, setPageSize } from "./paging";

describe("settings", () => {
  beforeEach(() => localStorage.clear());
  it("forgets only the chosen list", () => {
    localStorage.setItem("adv.bookmarks", "[]");
    localStorage.setItem("adv.zoom", "1.2");
    forget("adv.bookmarks");
    expect(localStorage.getItem("adv.bookmarks")).toBeNull();
    expect(localStorage.getItem("adv.zoom")).toBe("1.2");
  });
  it("lists the four remembered lists", () => {
    expect(FORGETTABLE.map(([, k]) => k)).toEqual(["adv.recent", "adv.searchHistory", "adv.bookmarks", "tool.history"]);
  });
  it("asks twice before the full reset and keeps the data until then", () => {
    const host = document.createElement("div");
    document.body.append(host);
    HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) { this.setAttribute("open", ""); };
    showSettings({ host, lang: "en", tr: (k: string) => k, notice: document.createElement("div"), relanguage: () => undefined } as never);
    const reset = [...host.querySelectorAll("button")].find((b) => b.textContent === "resetSettings")!;
    localStorage.setItem("theme", "light");
    reset.click();
    expect(reset.textContent).toBe("resetSettingsSure");
    expect(localStorage.getItem("theme")).toBe("light");
    host.remove();
  });

  it("opens a settings window that changes the page size and closes", () => {
    const host = document.createElement("div");
    document.body.append(host);
    const ui = { host, lang: "en" as const, tr: (k: string) => k, notice: document.createElement("div"), relanguage: () => undefined };
    HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) { this.setAttribute("open", ""); };
    HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) { this.removeAttribute("open"); this.dispatchEvent(new Event("close")); };
    showSettings(ui as never);
    const sel = host.querySelector<HTMLSelectElement>('select[aria-label="settingsPageSize"]')!;
    sel.value = "1000";
    sel.dispatchEvent(new Event("change"));
    expect(PAGE_SIZE).toBe(1000);
    expect(localStorage.getItem("adv.pageSize")).toBe("1000");
    setPageSize(300);
    host.querySelector("dialog")!.close();
    expect(host.querySelector("dialog")).toBeNull();
  });
});
