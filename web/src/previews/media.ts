import { toAppError } from "../api";
import { h } from "../dom";
import type { Ui } from "../ctx";
import { save, saved } from "../state";

export type MediaType = "audio" | "video";

const AUDIO_MIME: Record<string, string> = {
  mp3: "audio/mpeg",
  wav: "audio/wav",
  ogg: "audio/ogg",
  oga: "audio/ogg",
  opus: "audio/ogg; codecs=opus",
  flac: "audio/flac",
  m4a: "audio/mp4",
  aac: "audio/aac",
  wma: "audio/x-ms-wma",
};

const VIDEO_MIME: Record<string, string> = {
  mp4: "video/mp4",
  m4v: "video/mp4",
  mov: "video/quicktime",
  webm: "video/webm",
  avi: "video/x-msvideo",
  mkv: "video/x-matroska",
};

export function mediaType(path: string): MediaType | null {
  const ext = path.split(/[\\/]/).pop()?.split(".").pop()?.toLowerCase() ?? "";
  if (Object.hasOwn(AUDIO_MIME, ext)) return "audio";
  if (Object.hasOwn(VIDEO_MIME, ext)) return "video";
  return null;
}

export function mediaMime(path: string, type: MediaType): string {
  const ext = path.split(/[\\/]/).pop()?.split(".").pop()?.toLowerCase() ?? "";
  return (type === "audio" ? AUDIO_MIME : VIDEO_MIME)[ext] ?? (type === "audio" ? "application/octet-stream" : "video/mp4");
}

/** Extracts min/max peaks from decoded channels; works for compressed formats as well as WAV. */
export function decodedAudioPeaks(
  channels: readonly Float32Array[],
  length: number,
  buckets: number,
): Array<[number, number]> {
  if (!channels.length || length <= 0 || buckets <= 0) return [];
  const count = Math.min(Math.floor(buckets), length);
  const peaks: Array<[number, number]> = Array.from({ length: count }, () => [1, -1]);
  for (const channel of channels) {
    for (let i = 0; i < Math.min(length, channel.length); i++) {
      const slot = peaks[Math.min(count - 1, Math.floor((i * count) / length))]!;
      slot[0] = Math.min(slot[0], channel[i]!);
      slot[1] = Math.max(slot[1], channel[i]!);
    }
  }
  return peaks;
}

function paintWave(canvas: HTMLCanvasElement, peaks: Array<[number, number]>, progress: number): void {
  const ctx = canvas.getContext("2d");
  if (!ctx) return;
  const { width, height } = canvas;
  ctx.clearRect(0, 0, width, height);
  const mid = height / 2;
  const playhead = Math.max(0, Math.min(width, progress * width));
  const style = getComputedStyle(canvas);
  const played = style.getPropertyValue("--gold").trim() || "#d4a84f";
  const unplayed = style.getPropertyValue("--muted").trim() || "#888";
  peaks.forEach(([lo, hi], i) => {
    const x = (i / peaks.length) * width;
    ctx.fillStyle = x < playhead ? played : unplayed;
    const top = mid - hi * mid;
    const bottom = mid - lo * mid;
    ctx.fillRect(x, top, Math.max(1, width / peaks.length), Math.max(1, bottom - top));
  });
  ctx.fillStyle = played;
  ctx.fillRect(playhead, 0, 2, height);
}

/** Plays an ordinary media file with the codecs available in the embedded WebView2/Chromium. */
export async function mediaPane(
  ui: Ui,
  path: string,
  type: MediaType,
  isCurrent: () => boolean = () => true,
): Promise<HTMLElement> {
  const box = h("div", { class: "native-media-pane fill" });
  const note = h("p", { class: "muted compact" });
  const player = h(type, { class: "native-media-player" }) as HTMLMediaElement;
  player.controls = true;
  player.preload = "metadata";
  if (type === "video") (player as HTMLVideoElement).playsInline = true;
  box.append(player);

  let canvas: HTMLCanvasElement | null = null;
  let peaks: Array<[number, number]> = [];
  if (type === "audio") {
    const toggle = h("input", { attrs: { type: "checkbox", "aria-label": "Show waveform" } });
    toggle.checked = saved("adv.dockWave") !== "0";
    canvas = h("canvas", { class: "media-wave", attrs: { width: "900", height: "64", role: "slider", tabindex: "0", "aria-label": "Audio waveform; click to seek" } });
    canvas.style.display = toggle.checked ? "block" : "none";
    canvas.style.width = "100%";
    canvas.style.height = "64px";
    canvas.style.cursor = "pointer";
    const wave = canvas;
    toggle.addEventListener("change", () => {
      save("adv.dockWave", toggle.checked ? "1" : "0");
      wave.style.display = toggle.checked ? "block" : "none";
    });
    const label = h("label", { class: "dock-wave-toggle" }, toggle, " Waveform");
    box.append(label, wave);
    wave.addEventListener("click", (event: MouseEvent) => {
      const duration = player.duration;
      if (Number.isFinite(duration) && duration > 0) {
        const rect = wave.getBoundingClientRect();
        player.currentTime = Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width)) * duration;
      }
    });
    wave.addEventListener("keydown", (event: KeyboardEvent) => {
      if (event.key === "ArrowLeft" || event.key === "ArrowRight") {
        event.preventDefault();
        if (Number.isFinite(player.duration)) player.currentTime = Math.max(0, Math.min(player.duration, player.currentTime + (event.key === "ArrowRight" ? 5 : -5)));
      }
    });
    player.addEventListener("timeupdate", () => paintWave(wave, peaks, player.duration > 0 ? player.currentTime / player.duration : 0));
    player.addEventListener("seeked", () => paintWave(wave, peaks, player.duration > 0 ? player.currentTime / player.duration : 0));
  }
  box.append(note);

  if (!ui.api) {
    note.textContent = "The desktop media backend is not available.";
    return box;
  }

  try {
    const bytes = await ui.api.media(path);
    if (!isCurrent()) {
      player.remove();
      return box;
    }
    const mime = mediaMime(path, type);
    player.src = ui.blobUrl(bytes, mime);
    player.addEventListener("error", () => {
      note.textContent = "This codec or container is not supported by the embedded WebView. Try converting the file to MP4 (H.264/AAC), WebM, MP3 or WAV.";
    }, { once: true });
    const supported = player.canPlayType(mime);
    if (!supported) {
      note.textContent = "The embedded WebView does not report support for this media type. Playback may fail if its codecs are unavailable.";
    } else {
      note.textContent = "";
    }

    // Decode a copy of the source bytes only for visualization. The native player remains the
    // sole playback engine, so waveform seeking and the audio controls cannot drift apart.
    if (type === "audio" && canvas && typeof window.AudioContext !== "undefined") {
      const wave = canvas;
      const AudioContextCtor = window.AudioContext;
      const context = new AudioContextCtor();
      try {
        const decoded = await context.decodeAudioData(bytes.slice(0));
        if (!isCurrent()) return box;
        const channels = Array.from({ length: decoded.numberOfChannels }, (_, i) => decoded.getChannelData(i));
        peaks = decodedAudioPeaks(channels, decoded.length, wave.width);
        paintWave(wave, peaks, player.duration > 0 ? player.currentTime / player.duration : 0);
      } catch {
        // Playback may still work when the browser cannot decode this format for analysis.
        note.textContent = note.textContent || "Waveform is unavailable for this audio format.";
      } finally {
        await context.close().catch(() => undefined);
      }
    }
  } catch (error) {
    note.textContent = toAppError(error).detail;
    player.remove();
  }
  return box;
}
