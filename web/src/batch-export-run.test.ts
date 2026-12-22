// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { batchExportButton } from "./batch-export";
import { t } from "./i18n";

function fakeUi(saved: { path: string; dest: string }[], failOn = "") {
  const notice = document.createElement("div");
  const errors: unknown[] = [];
  const ui = {
    lang: "en",
    tr: (k: Parameters<typeof t>[1]) => t("en", k),
    notice,
    dialogs: { pickFolder: () => Promise.resolve("C:\\out") },
    api: {
      saveAs: (a: { path: string; dest: string }) => {
        if (a.path.endsWith(failOn) && failOn !== "") return Promise.reject(new Error("disk full"));
        saved.push(a);
        return Promise.resolve();
      },
    },
    clearError: () => undefined,
    showError: (e: unknown) => errors.push(e),
  };
  return { ui: ui as unknown as Parameters<typeof batchExportButton>[0], notice, errors };
}
const tick = (): Promise<void> => new Promise((r) => setTimeout(r, 0));

describe("batch export run", () => {
  it("writes each safe file, skips unsafe names and reports the count", async () => {
    const saved: { path: string; dest: string }[] = [];
    const { ui, notice } = fakeUi(saved);
    const btn = batchExportButton(ui, "data/Packs", ["a.bin", "..", "b\\c", "d.bin"]);
    btn.click();
    await tick();
    btn.click();
    await tick();
    await tick();
    expect(saved.map((s) => s.dest)).toEqual(["C:\\out\\a.bin", "C:\\out\\d.bin"]);
    expect(notice.textContent).toContain("2");
  });

  it("goes on after a failed file and reports every count", async () => {
    const saved: { path: string; dest: string }[] = [];
    const { ui, errors, notice } = fakeUi(saved, "b.bin");
    const btn = batchExportButton(ui, "x", ["a.bin", "b.bin", "c.bin", "bad/name"]);
    btn.click();
    await tick();
    btn.click();
    for (let i = 0; i < 6; i++) await tick();
    expect(saved.map((x) => x.path)).toEqual(["x/a.bin", "x/c.bin"]);
    expect(errors).toHaveLength(1);
    expect(notice.textContent).toContain("Saved 2 of 4 files");
    expect(notice.textContent).toContain("Failed: 1");
    expect(notice.textContent).toContain("Skipped for an unsafe name: 1");
  });

  it("does not cut a big folder: every one of 6000 files is written", async () => {
    const saved: { path: string; dest: string }[] = [];
    const { ui, notice } = fakeUi(saved);
    const names = Array.from({ length: 6000 }, (_, i) => `f${i}.bin`);
    const btn = batchExportButton(ui, "x", names);
    btn.click();
    await tick();
    expect(btn.textContent).toContain("6000");
    btn.click();
    for (let i = 0; i < 20 && saved.length < 6000; i++) await tick();
    expect(saved).toHaveLength(6000);
    expect(notice.textContent).toContain("Saved 6000 of 6000 files");
  });

  it("keeps names that differ only in letter case apart", async () => {
    const saved: { path: string; dest: string }[] = [];
    const { ui } = fakeUi(saved);
    const btn = batchExportButton(ui, "x", ["Tex.bin", "tex.bin"]);
    btn.click();
    await tick();
    btn.click();
    for (let i = 0; i < 4; i++) await tick();
    expect(saved.map((x) => x.dest)).toEqual(["C:\\out\\Tex.bin", "C:\\out\\tex (2).bin"]);
  });

  it("writes nothing until the second click confirms", async () => {
    const saved: { path: string; dest: string }[] = [];
    const { ui } = fakeUi(saved);
    const btn = batchExportButton(ui, "x", ["a.bin"]);
    btn.click();
    await tick();
    expect(saved).toHaveLength(0);
    expect(btn.textContent).toContain("C:\\out");
    btn.click();
    await tick();
    await tick();
    expect(saved).toHaveLength(1);
  });

  it("is disabled when no file is usable", () => {
    const { ui } = fakeUi([]);
    expect((batchExportButton(ui, "x", ["..", "a/b"]) as HTMLButtonElement).disabled).toBe(true);
  });
});
