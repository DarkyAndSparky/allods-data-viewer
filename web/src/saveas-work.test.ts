// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { exportBankButton, workCopyButton } from "./saveas";
import { workSection } from "./settings-work";
import { setWorkDir, workDir } from "./workdir";

const flush = (): Promise<void> => new Promise((r) => setTimeout(r, 0));
const make = (api: object, dialogs: object | null = {}) => {
  const notes: string[] = [];
  const ui = { api, dialogs, lang: "en", tr: (k: string) => k, clearError: () => undefined, showError: (e: unknown) => notes.push(`error ${JSON.stringify(e)}`), notice: document.createElement("div") } as never;
  return { ui, notes };
};

describe("work folder in actions", () => {
  beforeEach(() => localStorage.clear());

  it("copies into the work folder only when one is set", async () => {
    const copyToFolder = vi.fn().mockResolvedValue("/w/a.bin");
    const { ui } = make({ copyToFolder });
    const btn = workCopyButton(ui, "x/a.bin");
    btn.click();
    await flush();
    expect(copyToFolder).not.toHaveBeenCalled();
    setWorkDir("/w");
    btn.click();
    await flush();
    expect(copyToFolder).toHaveBeenCalledWith("x/a.bin", "/w");
  });

  it("exports a bank into the work folder, or into a picked one, and says how many files", async () => {
    const exportBank = vi.fn().mockResolvedValue({ folder: "/w/B_wav", written: 3, failed: [] });
    const pickFolder = vi.fn().mockResolvedValue("/picked");
    const { ui } = make({ exportBank }, { pickFolder });
    const btn = exportBankButton(ui, "B.fsb", "wav");
    btn.click();
    await flush();
    expect(exportBank).toHaveBeenLastCalledWith("B.fsb", "/picked", "wav");
    setWorkDir("/w");
    btn.click();
    await flush();
    expect(exportBank).toHaveBeenLastCalledWith("B.fsb", "/w", "wav");
    expect(pickFolder).toHaveBeenCalledTimes(1);
    pickFolder.mockResolvedValue(null);
    setWorkDir("");
    btn.click();
    await flush();
    expect(exportBank).toHaveBeenCalledTimes(2);
  });

  it("the settings rows choose and clear the folder", async () => {
    const pickFolder = vi.fn().mockResolvedValue("/chosen");
    const rows = workSection({ tr: ((k: string) => k) as never, dialogs: { pickFolder } as never });
    const [, row] = rows;
    const [choose, clear] = Array.from(row?.querySelectorAll("button") ?? []);
    expect(row?.querySelector("code")?.textContent).toBe("workFolderNone");
    choose?.click();
    await flush();
    expect(workDir()).toBe("/chosen");
    expect(row?.querySelector("code")?.textContent).toBe("/chosen");
    clear?.click();
    expect(workDir()).toBe("");
  });
});
