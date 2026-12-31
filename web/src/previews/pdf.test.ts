import { describe, expect, it } from "vitest";
import { pdfType } from "./pdf";

describe("PDF format detection", () => {
  it("recognises PDF extensions case-insensitively", () => {
    expect(pdfType("manual.pdf")).toBe(true);
    expect(pdfType("C:\\archive\\REPORT.PDF")).toBe(true);
  });
  it("does not claim other files", () => {
    expect(pdfType("manual.docx")).toBe(false);
    expect(pdfType("archive.pak")).toBe(false);
  });
});
