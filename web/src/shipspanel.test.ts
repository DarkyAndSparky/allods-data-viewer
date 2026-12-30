import { describe, expect, it } from "vitest";
import { chooseOnly, parseShip, shortName } from "./shipspanel";

const doc = JSON.stringify({
  vessel: "Solo/Vessels/Ship1",
  equipment: [
    { name: "Hull/V_1_1", class: null, components: [{ name: "Board_small_00", attach: { slot: "Slot_Board", model: { geometry: "a.xdb" } }, states: [{ name: "Color_01" }, { name: "Color_02" }] }] },
    { name: "Hull/V_1_2", class: null, components: [{ name: "Nose", attach: null, states: [] }] },
    { name: "Cannon", class: "vessel_weapon_boards", components: [] },
  ],
});

describe("the ships panel", () => {
  it("reads items, parts and paint jobs from the JSON of adv vessel", () => {
    const s = parseShip(doc);
    expect(s.vessel).toBe("Solo/Vessels/Ship1");
    expect(s.items.map((i) => i.name)).toEqual(["Hull/V_1_1", "Hull/V_1_2", "Cannon"]);
    expect(s.items[0]?.parts[0]).toEqual({ name: "Board_small_00", slot: "Slot_Board", model: "a.xdb" });
    expect(s.paints).toEqual(["Color_01", "Color_02"]);
  });

  it("gives an empty ship for text that is not the document", () => {
    expect(parseShip("not json")).toEqual({ vessel: "", items: [], paints: [] });
    expect(parseShip("{}").items).toEqual([]);
  });

  it("'only this' swaps one item for another of its class and keeps the rest", () => {
    const s = parseShip(doc);
    const all = new Set(s.items.map((i) => i.name));
    expect([...chooseOnly(s.items, all, "Hull/V_1_2")].sort()).toEqual(["Cannon", "Hull/V_1_2"]);
  });

  it("shortens database names", () => {
    expect(shortName("Solo/Mechanics/Vessels/Devices/V1/Cannons/CannonHeavy2.(VesselItem).xdb")).toBe("CannonHeavy2");
    expect(shortName("plain")).toBe("plain");
  });
});
