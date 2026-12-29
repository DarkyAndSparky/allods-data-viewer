import { describe, expect, it } from "vitest";
import { wavePeaks } from "./wavepeaks";

function wav(samples: number[], channels = 1): ArrayBuffer {
  const b = new ArrayBuffer(44 + samples.length * 2);
  const v = new DataView(b);
  const tag = (o: number, s: string): void => [...s].forEach((c, i) => v.setUint8(o + i, c.charCodeAt(0)));
  tag(0, "RIFF");
  v.setUint32(4, 36 + samples.length * 2, true);
  tag(8, "WAVEfmt ");
  v.setUint32(16, 16, true);
  v.setUint16(20, 1, true);
  v.setUint16(22, channels, true);
  v.setUint32(24, 8000, true);
  v.setUint32(28, 8000 * channels * 2, true);
  v.setUint16(32, channels * 2, true);
  v.setUint16(34, 16, true);
  tag(36, "data");
  v.setUint32(40, samples.length * 2, true);
  samples.forEach((s, i) => v.setInt16(44 + i * 2, s, true));
  return b;
}

describe("wavePeaks", () => {
  it("cuts the sound into buckets of lowest and highest sample", () => {
    expect(wavePeaks(wav([0, 100, -200, 50]), 2)).toEqual([[0, 100], [-200, 50]]);
  });
  it("mixes channels and never asks for more buckets than frames", () => {
    expect(wavePeaks(wav([10, -10, 20, -20], 2), 50)).toEqual([[-10, 10], [-20, 20]]);
  });
  it("returns nothing for what is not a 16-bit WAV", () => {
    expect(wavePeaks(new ArrayBuffer(10), 4)).toEqual([]);
    expect(wavePeaks(wav([]), 4)).toEqual([]);
  });
});
