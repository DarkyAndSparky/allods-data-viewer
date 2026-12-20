// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { rememberBank, rememberStream, seekMedia, stepTrack, toggleMute, togglePlay, wireMediaSession } from "./mediakeys";

function fakeUi(over: Record<string, unknown> = {}) {
  const audio = document.createElement("audio");
  audio.setAttribute("src", "blob:x");
  Object.defineProperty(audio, "paused", { value: false, configurable: true });
  audio.play = vi.fn(async () => {});
  audio.pause = vi.fn();
  const played: [string, number][] = [];
  const selected: string[] = [];
  const ui = {
    dockAudio: audio,
    player: null,
    notice: document.createElement("div"),
    tr: (k: string) => k,
    selected: "d/a.bnk",
    api: { listDir: async () => [{ name: "a.bnk", is_dir: false, kind: "audio" }, { name: "b.bnk", is_dir: false, kind: "audio" }, { name: "c.png", is_dir: false, kind: "texture" }] },
    select: async (p: string) => void (selected.push(p), rememberBank(p, ["one", "two"])),
    play: async (p: string, i: number) => void played.push([p, i]),
    ...over,
  };
  return { ui: ui as never, notice: ui.notice, audio, played, selected };
}

describe("media keys", () => {
  it("pauses the playing dock sound and seeks it", () => {
    const { ui, audio } = fakeUi();
    expect(togglePlay(ui)).toBe(true);
    expect(audio.pause).toHaveBeenCalled();
    audio.currentTime = 30;
    seekMedia(ui, -10);
    expect(audio.currentTime).toBe(20);
    seekMedia(ui, -100);
    expect(audio.currentTime).toBe(0);
  });

  it("mutes and unmutes and says which", () => {
    const { ui, audio, notice } = fakeUi();
    expect(toggleMute(ui)).toBe(true);
    expect(audio.muted).toBe(true);
    expect(notice.textContent).toContain("soundOff");
    toggleMute(ui);
    expect(audio.muted).toBe(false);
    expect(notice.textContent).toContain("soundOn");
  });

  it("does nothing when nothing plays", () => {
    const { ui, audio } = fakeUi();
    audio.removeAttribute("src");
    expect(togglePlay(ui)).toBe(false);
    expect(toggleMute(ui)).toBe(false);
  });

  it("next goes to the next stream, then to the next sound file", async () => {
    const { ui, played, selected } = fakeUi();
    rememberBank("d/a.bnk", ["one", "two"]);
    rememberStream("d/a.bnk", 0);
    await stepTrack(ui, 1);
    expect(played).toEqual([["d/a.bnk", 1]]);
    rememberStream("d/a.bnk", 1);
    await stepTrack(ui, 1);
    expect(selected).toEqual(["d/b.bnk"]);
    expect(played[1]).toEqual(["d/b.bnk", 0]);
  });

  it("registers the system media keys", () => {
    const handlers: Record<string, unknown> = {};
    Object.defineProperty(navigator, "mediaSession", { value: { setActionHandler: (a: string, f: unknown) => void (handlers[a] = f), metadata: null }, configurable: true });
    wireMediaSession(fakeUi().ui);
    for (const a of ["play", "pause", "stop", "previoustrack", "nexttrack", "seekbackward", "seekforward", "seekto"]) expect(handlers[a]).toBeTypeOf("function");
  });
});
