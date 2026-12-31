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
  player.preload = "metadata";
  if (type === "video") {
    player.controls = true;
    (player as HTMLVideoElement).playsInline = true;
  } else {
    // Reuse the native media element as the playback engine, while drawing the waveform
    // inside the same seek timeline rather than as a detached row below native controls.
    player.controls = false;
  }
  box.append(player);

  let canvas: HTMLCanvasElement | null = null;
  let peaks: Array<[number, number]> = [];
  if (type === "audio") {
    const controls = h("div", { class: "media-audio-controls" });
    const play = h("button", { class: "btn", text: "Play", attrs: { type: "button" } });
    const current = h("span", { class: "muted media-time", text: "0:00" });
    const duration = h("span", { class: "muted media-time", text: "0:00" });
    const timeline = h("div", { class: "media-timeline" });
    const wave = h("canvas", { class: "media-wave", attrs: { width: "900", height: "48", "aria-hidden": "true" } });
    const seek = h("input", {
      class: "media-seek",
      attrs: { type: "range", min: "0", max: "1000", step: "1", value: "0", "aria-label": "Seek audio" },
    }) as HTMLInputElement;
    canvas = wave;
    const toggle = h("input", { attrs: { type: "checkbox", "aria-label": "Show waveform" } });
    toggle.checked = saved("adv.dockWave") !== "0";
    wave.hidden = !toggle.checked;
    toggle.addEventListener("change", () => {
      save("adv.dockWave", toggle.checked ? "1" : "0");
      wave.hidden = !toggle.checked;
    });
    const label = h("label", { class: "dock-wave-toggle" }, toggle, " Waveform");
    timeline.append(wave, seek);
    controls.append(play, current, timeline, duration, label);
    box.append(controls);

    const clock = (seconds: number): string => {
      if (!Number.isFinite(seconds) || seconds < 0) return "0:00";
      const mins = Math.floor(seconds / 60);
      return `${mins}:${Math.floor(seconds % 60).toString().padStart(2, "0")}`;
    };
    const refresh = (): void => {
      const total = Number.isFinite(player.duration) ? player.duration : 0;
      const at = Number.isFinite(player.currentTime) ? player.currentTime : 0;
      current.textContent = clock(at);
      duration.textContent = clock(total);
      const progress = total > 0 ? Math.round((at / total) * 1000) / 10 : 0;
      seek.value = String(Math.round(progress * 10));
      timeline.style.background = `linear-gradient(to right, var(--gold) 0%, var(--gold) ${progress}%, var(--control) ${progress}%, var(--control) 100%)`;
      play.textContent = player.paused ? "Play" : "Pause";
      if (canvas) paintWave(canvas, peaks, total > 0 ? at / total : 0);
    };
    play.addEventListener("click", () => {
      if (player.paused) void player.play().catch((error: unknown) => {
        note.textContent = toAppError(error).detail;
      });
      else player.pause();
    });
    seek.addEventListener("input", () => {
      if (Number.isFinite(player.duration) && player.duration > 0) {
        player.currentTime = (Number(seek.value) / 1000) * player.duration;
      }
    });
    for (const event of ["loadedmetadata", "durationchange", "timeupdate", "seeked", "play", "pause", "ended"]) {
      player.addEventListener(event, refresh);
    }
    refresh();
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

    // Waveform analysis is optional and must never delay player creation or disable playback.
    if (type === "audio" && canvas && typeof window.AudioContext !== "undefined") {
      const wave = canvas;
      void (async () => {
        let context: AudioContext | null = null;
        try {
          const AudioContextCtor = window.AudioContext;
          context = new AudioContextCtor();
          const decoded = await context.decodeAudioData(bytes.slice(0));
          if (!isCurrent()) return;
          const channels = Array.from({ length: decoded.numberOfChannels }, (_, i) => decoded.getChannelData(i));
          peaks = decodedAudioPeaks(channels, decoded.length, wave.width);
          paintWave(wave, peaks, player.duration > 0 ? player.currentTime / player.duration : 0);
        } catch {
          // A Web Audio failure is non-fatal: native playback remains available.
          note.textContent = note.textContent || "Waveform is unavailable for this audio format.";
        } finally {
          if (context) await context.close().catch(() => undefined);
        }
      })();
    }
  } catch (error) {
    note.textContent = toAppError(error).detail;
    player.remove();
  }
  return box;
}
