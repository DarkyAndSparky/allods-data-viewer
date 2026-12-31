import { describe, expect, it } from "vitest";
import { mediaMime, mediaType } from "./media";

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
    expect(mediaType("movie.ogv")).toBe("video");
    expect(mediaType("resource.bin")).toBeNull();
  });
});
