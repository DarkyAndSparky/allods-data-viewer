// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { showPropSearch } from "./propsearch";

describe("search by properties", () => {
  beforeEach(() => {
    document.body.replaceChildren();
    HTMLDialogElement.prototype.showModal ||= function (this: HTMLDialogElement) { this.open = true; };
    HTMLDialogElement.prototype.close ||= function (this: HTMLDialogElement) { this.open = false; this.dispatchEvent(new Event("close")); };
  });

  it("sends the limits that were typed and opens a found file", async () => {
    const queryFiles = vi.fn().mockResolvedValue([{ path: "a/b.(Texture).bin", kind: "texture", size: 2048, width: 512, height: 256 }]);
    const select = vi.fn();
    showPropSearch({ host: document.body, tr: ((k: string) => k) as never, api: { queryFiles } as never, select, searchScope: () => "a" });
    const [kind, name, size, w, hh] = [document.querySelector("select")!, ...document.querySelectorAll("input")] as [HTMLSelectElement, HTMLInputElement, HTMLInputElement, HTMLInputElement, HTMLInputElement];
    kind.value = "texture";
    name.value = "*.bin";
    size.value = "1000";
    w.value = "256";
    hh.value = "";
    document.querySelector<HTMLButtonElement>(".prop-form button")!.click();
    await new Promise((r) => setTimeout(r, 5));
    expect(queryFiles).toHaveBeenCalledWith({ under: "a", kind: "texture", name: "*.bin", minSize: 1000, minWidth: 256, minHeight: undefined, minVertices: undefined, maxVertices: undefined, limit: 200 });
    expect(document.body.textContent).toContain("512×256");
    document.querySelector<HTMLButtonElement>(".hit-list button")!.click();
    expect(select).toHaveBeenCalledWith("a/b.(Texture).bin");
  });
});
