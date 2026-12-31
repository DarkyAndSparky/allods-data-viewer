import { describe, expect, it } from "vitest";
import { officeType } from "./office";

describe("office format detection", () => {
  it.each([["a.docx","docx"],["a.xlsx","xlsx"],["a.pptx","pptx"],["a.odt","odt"],["a.ods","ods"],["a.odp","odp"],["a.doc","legacy"],["a.xls","legacy"],["a.ppt","legacy"]] as const)("recognises %s", (path, expected) => expect(officeType(path)).toBe(expected));
  it("ignores non-office files", () => { expect(officeType("movie.mp4")).toBeNull(); expect(officeType("x.pak")).toBeNull(); });
});
