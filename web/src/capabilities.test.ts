// @vitest-environment jsdom
import layoutSource from "./layout.ts?raw";
import capabilitiesJson from "../../crates/desktop/capabilities/default.json?raw";
import { describe, expect, it } from "vitest";

/** Window calls that `core:default` already allows (they only read state or listen). */
const READ_ONLY = new Set([
  "isFullscreen", "isMaximized", "isMinimized", "isFocused", "isDecorated", "isResizable", "isVisible",
  "innerSize", "outerSize", "innerPosition", "outerPosition", "scaleFactor", "title", "theme",
  "onResized", "onMoved", "onFocusChanged", "onScaleChanged", "listen", "once",
]);

const kebab = (s: string): string => s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

describe("window permissions", () => {
  const granted = new Set((JSON.parse(capabilitiesJson as string) as { permissions: string[] }).permissions);
  const used = new Set<string>();
  for (const m of (layoutSource as string).matchAll(/\bwin\.([a-zA-Z]+)\(/g)) used.add(m[1] ?? "");

  it("sees the window calls of layout.ts", () => {
    expect(used.size).toBeGreaterThan(3);
  });

  it("grants every window call that core:default does not", () => {
    for (const name of used) {
      if (READ_ONLY.has(name) || name === "onCloseRequested") continue;
      expect(granted.has(`core:window:allow-${kebab(name)}`), `${name} needs core:window:allow-${kebab(name)}`).toBe(true);
    }
  });

  it("onCloseRequested ends in destroy(), which needs its own permission", () => {
    if (used.has("onCloseRequested")) {
      expect(granted.has("core:window:allow-destroy")).toBe(true);
      expect(granted.has("core:window:allow-close")).toBe(true);
    }
  });
});
