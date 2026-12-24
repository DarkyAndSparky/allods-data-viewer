// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { installDisclosure } from "./disclosure";

describe("disclosure headings", () => {
  it("say on hover what a click does, and follow the state", () => {
    const stop = installDisclosure((k) => (k === "disclosureOpen" ? "show" : "hide"));
    document.body.innerHTML = "<details><summary>Console</summary>x</details>";
    const d = document.querySelector("details")!;
    const s = d.querySelector("summary")!;
    s.dispatchEvent(new Event("pointerover", { bubbles: true }));
    expect(s.title).toBe("show");
    d.open = true;
    d.dispatchEvent(new Event("toggle"));
    expect(s.title).toBe("hide");
    stop();
  });
});
