import { describe, expect, it } from "vitest";
import { soundMime } from "./audiomime";

const buf = (...b: number[]): ArrayBuffer => new Uint8Array(b).buffer;

describe("soundMime", () => {
  it("knows WAV, MP3 with a frame sync and MP3 with an ID3 tag", () => {
    expect(soundMime(buf(0x52, 0x49, 0x46, 0x46, 0, 0))).toBe("audio/wav");
    expect(soundMime(buf(0xff, 0xfb, 0xd0, 0x40))).toBe("audio/mpeg");
    expect(soundMime(buf(0x49, 0x44, 0x33, 3, 0))).toBe("audio/mpeg");
  });
  it("falls back to WAV for anything else and for empty data", () => {
    expect(soundMime(buf(1, 2, 3, 4))).toBe("audio/wav");
    expect(soundMime(new ArrayBuffer(0))).toBe("audio/wav");
  });
});
