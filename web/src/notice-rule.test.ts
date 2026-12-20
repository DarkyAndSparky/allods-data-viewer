// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { withBrowse } from "./pathpick";

const sources = import.meta.glob(["./*.ts", "./previews/*.ts", "!./**/*.test.ts"], { query: "?raw", import: "default", eager: true }) as Record<string, string>;

describe("every notice can be closed", () => {
  it("no code writes into the notice box directly (use showNotice: it adds the close button and a timeout)", () => {
    const bad = Object.entries(sources)
      .filter(([f]) => !f.endsWith("/notice.ts") && !f.endsWith("/app.ts"))
      .filter(([, text]) => /\bnotice\.(textContent|innerHTML)\s*=|\bnotice\.hidden\s*=\s*false/.test(text))
      .map(([f]) => f);
    expect(bad).toEqual([]);
  });
});

describe("path boxes", () => {
  const tr = (k: string) => k;
  it("get a Folder and a File button for either, and fill the box from the dialog", async () => {
    const input = document.createElement("input");
    let heard = 0;
    input.addEventListener("input", () => heard++);
    const dialogs = { pickFolder: async () => "C:\\clients\\a", pickFile: async () => "C:\\x.pak", saveTo: async () => null };
    const row = withBrowse(input, "either", dialogs as never, tr as never);
    const buttons = row.querySelectorAll("button");
    expect(buttons.length).toBe(2);
    buttons[0]?.click();
    await new Promise((r) => setTimeout(r));
    expect(input.value).toBe("C:\\clients\\a");
    expect(heard).toBe(1);
  });
  it("a cancelled dialog keeps the text and a new archive uses Save as", async () => {
    const input = document.createElement("input");
    input.value = "keep";
    let asked = "";
    const dialogs = { pickFolder: async () => null, pickFile: async () => null, saveTo: async (n: string) => ((asked = n), null) };
    const row = withBrowse(input, "newpak", dialogs as never, tr as never);
    expect(row.querySelectorAll("button").length).toBe(1);
    row.querySelector("button")?.click();
    await new Promise((r) => setTimeout(r));
    expect(input.value).toBe("keep");
    expect(asked).toBe("keep");
  });
  it("without dialogs there are no buttons", () => {
    expect(withBrowse(document.createElement("input"), "pak", null, ((k: string) => k) as never).querySelectorAll("button").length).toBe(0);
  });
});
