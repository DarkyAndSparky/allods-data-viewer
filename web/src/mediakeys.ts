import type { Ui } from "./ctx";
import { showNotice } from "./notice";
import { neighbour } from "./stepping";
import { baseName, joinPath } from "./paths";

/** Seconds a seek key jumps. */
export const SEEK_SECONDS = 10;

/** The streams of the sound bank on show, and the one played last (-1: none yet). */
interface Bank {
  path: string;
  names: string[];
  index: number;
}
let bank: Bank | null = null;

export function rememberBank(path: string, names: string[]): void {
  bank = { path, names, index: -1 };
}

export function rememberStream(path: string, index: number): void {
  if (bank?.path === path) bank.index = index;
}

type MediaUi = Pick<Ui, "player" | "dockAudio" | "api" | "selected" | "select" | "play" | "notice" | "tr">;

/** What the media keys control now: the sound in the dock while it plays, else the video, else the dock. */
function active(ui: MediaUi): "dock" | "video" | null {
  if (ui.dockAudio.getAttribute("src") && !ui.dockAudio.paused) return "dock";
  if (ui.player) return "video";
  return ui.dockAudio.getAttribute("src") ? "dock" : null;
}

export function togglePlay(ui: MediaUi): boolean {
  const a = active(ui);
  if (a === "video") ui.player?.toggle();
  else if (a === "dock") void (ui.dockAudio.paused ? ui.dockAudio.play().catch(() => undefined) : ui.dockAudio.pause());
  return a !== null;
}

export function pauseMedia(ui: MediaUi): void {
  ui.player?.pause();
  ui.dockAudio.pause();
}

export function seekMedia(ui: MediaUi, seconds: number): boolean {
  const a = active(ui);
  if (a === "video") ui.player?.seekBy(seconds);
  else if (a === "dock") ui.dockAudio.currentTime = Math.max(0, ui.dockAudio.currentTime + seconds);
  return a !== null;
}

export function seekMediaTo(ui: MediaUi, seconds: number): void {
  const a = active(ui);
  if (a === "video") ui.player?.seekTo(seconds);
  else if (a === "dock") ui.dockAudio.currentTime = Math.max(0, seconds);
}

/** Mutes or unmutes what plays; says which. */
export function toggleMute(ui: MediaUi): boolean {
  const a = active(ui);
  if (a === null) return false;
  const muted = a === "video" ? ui.player?.toggleMute() === true : (ui.dockAudio.muted = !ui.dockAudio.muted);
  showNotice(ui.notice, ui.tr(muted ? "soundOff" : "soundOn"), ui.tr("close"));
  return true;
}

/** The previous (-1) or next (1) track: the next stream of the sound bank, else the next sound or video file of the folder. */
export async function stepTrack(ui: MediaUi, delta: -1 | 1): Promise<void> {
  if (!ui.api) return;
  const a = active(ui);
  if (a === "dock" && bank) {
    const i = bank.index + delta;
    const name = bank.names[i];
    if (bank.index >= 0 && name !== undefined) return ui.play(bank.path, i, name);
  }
  const cur = a === "dock" && bank ? bank.path : ui.selected;
  if (cur === "") return;
  const cut = cur.lastIndexOf("/");
  const dir = cut < 0 ? "" : cur.slice(0, cut);
  const kind = a === "video" ? "video" : "audio";
  const items = (await ui.api.listDir(dir)).filter((i) => !i.is_dir && i.kind === kind);
  const next = neighbour(items.map((i) => i.name), baseName(cur), delta);
  if (next === null || next === baseName(cur)) return;
  await ui.select(joinPath(dir, next));
  if (kind === "video") return ui.player?.playWhenReady();
  const b = bank;
  if (b && b.names.length > 0) {
    const i = delta > 0 ? 0 : b.names.length - 1;
    await ui.play(b.path, i, b.names[i] ?? "");
  }
}

/** Connects the keyboard media keys of the system (play, pause, stop, previous, next, seek) to the same actions. */
export function wireMediaSession(ui: MediaUi): void {
  if (typeof navigator === "undefined" || !("mediaSession" in navigator)) return;
  const session = navigator.mediaSession;
  const title = (): void => {
    const t = bank && active(ui) === "dock" ? baseName(bank.path) : baseName(ui.selected);
    if (typeof MediaMetadata !== "undefined" && t !== "") session.metadata = new MediaMetadata({ title: t, artist: "Allods Data Viewer" });
  };
  const on = (action: MediaSessionAction, fn: (d: MediaSessionActionDetails) => void): void => {
    try {
      session.setActionHandler(action, (d) => {
        title();
        fn(d);
      });
    } catch {
      /* this engine does not know the action */
    }
  };
  on("play", () => void (active(ui) === "dock" ? ui.dockAudio.play().catch(() => undefined) : ui.player?.toggle()));
  on("pause", () => pauseMedia(ui));
  on("stop", () => pauseMedia(ui));
  on("previoustrack", () => void stepTrack(ui, -1));
  on("nexttrack", () => void stepTrack(ui, 1));
  on("seekbackward", (d) => void seekMedia(ui, -(d.seekOffset ?? SEEK_SECONDS)));
  on("seekforward", (d) => void seekMedia(ui, d.seekOffset ?? SEEK_SECONDS));
  on("seekto", (d) => d.seekTime !== undefined && seekMediaTo(ui, d.seekTime));
  ui.dockAudio.addEventListener("play", title);
}
