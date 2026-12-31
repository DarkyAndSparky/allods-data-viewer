import { toAppError } from "../api";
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
  box.append(player, note);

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
    const url = ui.blobUrl(bytes, mime);
    player.src = url;
    player.addEventListener("error", () => {
      note.textContent = "This codec or container is not supported by the embedded WebView. Try converting the file to MP4 (H.264/AAC), WebM, MP3 or WAV.";
    }, { once: true });
    const supported = player.canPlayType(mime);
    if (!supported) {
      note.textContent = "The embedded WebView does not report support for this media type. Playback may fail if its codecs are unavailable.";
    } else {
      note.textContent = "";
    }
  } catch (error) {
    note.textContent = toAppError(error).detail;
    player.remove();
  }
  return box;
}
