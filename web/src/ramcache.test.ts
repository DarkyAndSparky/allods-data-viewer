import { describe, expect, it } from "vitest";
import { makeApi, type Invoke } from "./api";

const backend = (byte: number): Invoke => ((cmd: string) =>
  Promise.resolve(cmd === "get_audio" ? new Uint8Array([byte]).buffer : "client")) as Invoke;
const first = async (b: Promise<ArrayBuffer>): Promise<number | undefined> => new Uint8Array(await b)[0];

describe("sound cache", () => {
  it("never serves one client's sound to another", async () => {
    let byte = 1;
    const api = makeApi(((cmd: string) => backend(byte)(cmd)) as Invoke);
    expect(await first(api.audio("a.bsb", 0))).toBe(1);
    byte = 2;
    expect(await first(api.audio("a.bsb", 0))).toBe(1); // cached
    await api.openPath("other");
    expect(await first(api.audio("a.bsb", 0))).toBe(2);
    expect(await first(makeApi(backend(3)).audio("a.bsb", 0))).toBe(3);
  });
});
