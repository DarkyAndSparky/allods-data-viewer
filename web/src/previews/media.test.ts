import { describe, expect, it } from "vitest";
import { decodedAudioPeaks, mediaMime, mediaType } from "./media";

describe("standalone media detection", () => {
  it.each([
    ["sound.mp3", "audio"],
    ["Packs/voice.WAV", "audio"],
    ["voice.ogg", "audio"],
    ["voice.flac", "audio"],
    ["voice.m4a", "audio"],
    ["movie.mp4", "video"],
    ["movie.webm", "video"],
    ["movie.avi", "video"],
    ["movie.mkv", "video"],
  ] as const)("recognises %s as %s", (path, expected) => {
    expect(mediaType(path)).toBe(expected);
  });

  it("does not mistake an MP4 video for audio", () => {
    expect(mediaType("cutscene.mp4")).toBe("video");
    expect(mediaMime("cutscene.mp4", "video")).toBe("video/mp4");
  });

  it("leaves game sound banks and unknown binary files to their existing viewers", () => {
    expect(mediaType("Interface.bsb")).toBeNull();
    expect(mediaType("movie.ogv")).toBeNull();
    expect(mediaType("resource.bin")).toBeNull();
  });
});

describe("decodedAudioPeaks", () => {
  it("extracts min/max peaks from decoded samples", () => {
    expect(decodedAudioPeaks([new Float32Array([0, 0.5, -0.75, 0.25])], 4, 2)).toEqual([
      [0, 0.5],
      [-0.75, 0.25],
    ]);
  });

  it("mixes channels and caps buckets to the decoded frame count", () => {
    const peaks = decodedAudioPeaks([
      new Float32Array([0.2, 0.1]),
      new Float32Array([-0.4, 0.8]),
    ], 2, 20);
    expect(peaks).toHaveLength(2);
    expect(peaks[0]![0]).toBeCloseTo(-0.4);
    expect(peaks[0]![1]).toBeCloseTo(0.2);
    expect(peaks[1]![0]).toBeCloseTo(0.1);
    expect(peaks[1]![1]).toBeCloseTo(0.8);
  });

  it("returns no peaks for empty input", () => {
    expect(decodedAudioPeaks([], 0, 100)).toEqual([]);
  });
});
