// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import { accordion, infoForm, infoSections } from "./infosections";
import { exportFolderButton } from "./saveas";
import { setWorkDir } from "./workdir";

const flush = (): Promise<void> => new Promise((r) => setTimeout(r, 0));
const sums = { bytes: 2048, crc32: "AABBCCDD", adler32: "1", md5: "m", sha256: "s" };
const ui = (api: object) => ({ api, dialogs: {}, lang: "en", tr: (k: string) => k, clearError: () => undefined, showError: () => undefined, notice: document.createElement("div") }) as never;

describe("info sections", () => {
  beforeEach(() => localStorage.clear());

  it("the panel builds checksums only when the section is opened and remembers it", async () => {
    const hexSums = vi.fn().mockResolvedValue(sums);
    const box = accordion(ui({ hexSums }), infoSections("a/b/c.bin", "Texture"));
    document.body.append(box);
    await flush();
    expect(hexSums).not.toHaveBeenCalled();
    expect(box.textContent).toContain("c.bin");
    const det = [...box.querySelectorAll("details")][2] as HTMLDetailsElement;
    det.open = true;
    det.dispatchEvent(new Event("toggle"));
    await flush();
    expect(hexSums).toHaveBeenCalledWith("a/b/c.bin");
    expect(det.textContent).toContain("AABBCCDD");
    expect(localStorage.getItem("adv.infoOpen.sums")).toBe("1");
  });

  it("the Information tab shows every section at once", async () => {
    const form = infoForm(ui({ hexSums: vi.fn().mockResolvedValue(sums) }), infoSections("a/c.bin", "Texture"));
    await flush();
    expect(form.querySelectorAll("section")).toHaveLength(3);
    expect(form.textContent).toContain("a/c.bin");
    expect(form.textContent).toContain("(2048)");
  });

  it("exports a folder into the work folder", async () => {
    const exportFolder = vi.fn().mockResolvedValue({ folder: "/w/a_raw", written: 2, failed: [] });
    setWorkDir("/w");
    exportFolderButton(ui({ exportFolder }), "a", "png").click();
    await flush();
    expect(exportFolder).toHaveBeenCalledWith("a", "/w", "png");
  });
});

describe("links of a model", () => {
  it("lists the textures of its parts and opens one on click", async () => {
    const select = vi.fn();
    const modelDeps = vi.fn().mockResolvedValue([
      { part: "body", role: "diffuse", resource: "a/b.(texture).xdb", path: "Data.pak/a/b.(Texture).bin" },
      { part: "body", role: "bump", resource: "a/n.(texture).xdb", path: null },
    ]);
    const base = ui({ modelDeps, hexSums: vi.fn() }) as unknown as Record<string, unknown>;
    const form = infoForm({ ...base, select } as never, infoSections("x/m.(Geometry).bin", "Model"));
    await flush();
    expect(modelDeps).toHaveBeenCalledWith("x/m.(Geometry).bin");
    form.querySelector<HTMLButtonElement>(".info-links button")!.click();
    expect(select).toHaveBeenCalledWith("Data.pak/a/b.(Texture).bin");
    expect(form.textContent).toContain("infoMissing");
    expect(infoSections("x/a.bin", "k").map((s) => s.id)).not.toContain("links");
  });
});
