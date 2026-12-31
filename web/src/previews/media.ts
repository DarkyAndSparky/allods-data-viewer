import { convertFileSrc } from "@tauri-apps/api/core";
import { toAppError } from "../api";
import { drawWaveform } from "../wavepeaks";
import { h } from "../dom";
import type { Ui } from "../ctx";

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

/** Plays audio from a bounded IPC Blob and video from a ranged Tauri asset URL. */
export async function mediaPane(ui: Ui, path: string, type: MediaType): Promise<HTMLElement> {
  const box = h("div", { class: "native-media-pane fill" });
  const note = h("p", { class: "muted compact" });
  const player = h(type, { class: "native-media-player" }) as HTMLMediaElement;
  player.controls = true;
  player.preload = "metadata";
  if (type === "video") (player as HTMLVideoElement).playsInline = true;

  let wave: HTMLCanvasElement | null = null;
  if (type === "audio") {
    wave = h("canvas", { class: "native-media-wave", attrs: { height: "48", width: "600", "aria-label": "Audio waveform" } });
    wave.addEventListener("click", (event: MouseEvent) => {
      const duration = player.duration;
      if (Number.isFinite(duration) && duration > 0) {
        player.currentTime = (event.offsetX / Math.max(1, wave!.clientWidth)) * duration;
      }
    });
  }
  box.append(player);
  if (wave) box.append(wave);
  box.append(note);

  if (!ui.api) {
    note.textContent = "The desktop media backend is not available.";
    return box;
  }

  player.addEventListener("error", () => {
    note.textContent = "This codec or container is not supported by the embedded WebView. Try converting the file to MP4 (H.264/AAC), WebM, MP3 or WAV.";
  }, { once: true });

  try {
    const mime = mediaMime(path, type);
    if (type === "video") {
      // The asset protocol supports byte-range requests; large videos are not copied into a Blob.
      const filePath = await ui.api.mediaPath(path);
      player.src = convertFileSrc(filePath);
    } else {
      const bytes = await ui.api.media(path);
      player.src = ui.blobUrl(bytes, mime);
      if (wave && !drawWaveform(wave, bytes)) wave.hidden = true;
    }
    const supported = player.canPlayType(mime);
    if (!supported) {
      note.textContent = "The embedded WebView does not report support for this media type. Playback may fail if its codecs are unavailable.";
    } else {
      note.textContent = "";
    }
  } catch (error) {
    note.textContent = toAppError(error).detail;
    player.remove();
    wave?.remove();
  }
  return box;
}
