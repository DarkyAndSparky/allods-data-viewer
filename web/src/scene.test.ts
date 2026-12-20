// @vitest-environment jsdom
import { beforeEach, describe, expect, it } from "vitest";
import { loadScene } from "./previews/scene";
import { DEFAULT_SCENE } from "./viewer";

describe("loadScene", () => {
  beforeEach(() => localStorage.clear());

  it("returns the defaults when nothing is stored", () => {
    expect(loadScene()).toEqual(DEFAULT_SCENE);
  });

  it("falls back to the defaults on unreadable storage", () => {
    localStorage.setItem("adv.scene", "{not json");
    expect(loadScene()).toEqual(DEFAULT_SCENE);
  });

  it("keeps valid values and ignores wrong or out-of-range ones", () => {
    localStorage.setItem(
      "adv.scene",
      JSON.stringify({ background: "gray", brightness: 250, lightPower: 9999, axes: "corner", grid: "sideways", floorSize: 50 }),
    );
    const s = loadScene();
    expect(s.background).toBe("gray");
    expect(s.brightness).toBe(250);
    expect(s.lightPower).toBe(DEFAULT_SCENE.lightPower);
    expect(s.axes).toBe("corner");
    expect(s.grid).toBe(DEFAULT_SCENE.grid);
    expect(s.floorSize).toBe(50);
  });
});

describe("light marker setting", () => {
  it("is off by default and read back from storage", async () => {
    const { loadScene } = await import("./previews/scene");
    expect(loadScene().showLight).toBe(false);
    localStorage.setItem("adv.scene", JSON.stringify({ showLight: true }));
    expect(loadScene().showLight).toBe(true);
    localStorage.removeItem("adv.scene");
  });
});
