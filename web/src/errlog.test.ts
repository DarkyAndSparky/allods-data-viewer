// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { clearErrorLog, errorReport, loggedErrors, logError } from "./errlog";
import { rememberVolume } from "./media";

describe("error log", () => {
  beforeEach(() => clearErrorLog());

  it("keeps the newest 100 errors and builds a report", () => {
    for (let i = 0; i < 105; i++) logError({ code: "format", detail: `bad ${i}` });
    expect(loggedErrors()).toHaveLength(100);
    expect(loggedErrors()[0]?.detail).toBe("bad 5");
    const r = errorReport("9.9.9");
    expect(r).toContain("Allods Data Viewer 9.9.9");
    expect(r).toContain("bad 104");
  });
});

describe("remembered volume", () => {
  it("restores and saves volume and mute", () => {
    localStorage.setItem("adv.volume", "0.25");
    localStorage.setItem("adv.muted", "1");
    const a = document.createElement("audio");
    rememberVolume(a);
    expect(a.volume).toBe(0.25);
    expect(a.muted).toBe(true);
    a.volume = 0.5;
    a.dispatchEvent(new Event("volumechange"));
    expect(localStorage.getItem("adv.volume")).toBe("0.5");
  });

  it("ignores a damaged stored value", () => {
    localStorage.setItem("adv.volume", "loud");
    const a = document.createElement("audio");
    rememberVolume(a);
    expect(a.volume).toBe(1);
  });
});
