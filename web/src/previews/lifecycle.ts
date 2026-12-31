import { disposePdfViewer } from "./pdf";

/** Stops viewers and media decoders whenever the main preview is left or rebuilt. */
export function disposePreviewResources(host: ParentNode): void {
  disposePdfViewer();
  host.querySelectorAll<HTMLMediaElement>("audio.native-media-player, video.native-media-player").forEach((player) => {
    player.pause();
    player.removeAttribute("src");
    player.load();
  });
}
