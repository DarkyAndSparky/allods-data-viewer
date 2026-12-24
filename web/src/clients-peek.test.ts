// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import type { Api } from "./api";
import { peekFile } from "./clients-peek";
import type { Ui } from "./ctx";
import { t } from "./i18n";

const ui = { lang: "en", tr: (k: never) => t("en", k), urls: [], blobUrl: () => "blob:x" } as unknown as Ui;

describe("the preview of a column", () => {
  it("shows the content summary of an event bank (.bev), not only its name", async () => {
    const api = {
      preview: () =>
        Promise.resolve({ kind: "bev", version: 5, project: "Allods", languages: [], chunks: [["FEV1", 12]], names: ["Evt1"], paths: [], banks: ["Bank1"], categories: [], waves: [], events: [], sounds: [] }),
    } as unknown as Api;
    const into = document.createElement("div");
    await peekFile(ui, api, "data/x.bev", into, () => true);
    expect(into.textContent).toContain("Allods");
    expect(into.textContent).toContain("Bank1");
  });

  it("falls back to the file name for a kind it cannot show", async () => {
    const api = { preview: () => Promise.reject(new Error("boom")) } as unknown as Api;
    const into = document.createElement("div");
    await peekFile(ui, api, "data/x.bin", into, () => true);
    expect(into.textContent).toContain("x.bin");
  });
});
