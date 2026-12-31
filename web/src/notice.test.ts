// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { showErrorNotice, showNotice } from "./notice";

afterEach(() => vi.useRealTimers());

describe("notice severity", () => {
  it("renders errors as persistent alert notices with the danger class", () => {
    vi.useFakeTimers();
    const box = document.createElement("div");
    showErrorNotice(box, "missing geometry", "Close");
    expect(box.hidden).toBe(false);
    expect(box.classList.contains("is-error")).toBe(true);
    expect(box.getAttribute("role")).toBe("alert");
    expect(box.textContent).toContain("missing geometry");
    vi.advanceTimersByTime(60_000);
    expect(box.hidden).toBe(false);
  });

  it("resets the danger class when a success notice replaces an error", () => {
    const box = document.createElement("div");
    showErrorNotice(box, "failure", "Close");
    showNotice(box, "saved", "Close");
    expect(box.classList.contains("is-error")).toBe(false);
    expect(box.getAttribute("role")).toBe("status");
    expect(box.textContent).toContain("saved");
  });
});
