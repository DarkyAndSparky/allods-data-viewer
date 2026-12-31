# Standalone audio and video previews

Ordinary media files are played inside the application window by the native HTML
`audio` and `video` elements.

This is separate from the existing game-resource viewers:

- `.fsb` and `.bsb` continue to use the sound-bank stream viewer and its export
  functions.
- `.ogv` continues to use the application's Theora decoder and frame player.

## Recognised standalone extensions

Audio: `.mp3`, `.wav`, `.ogg`, `.oga`, `.opus`, `.flac`, `.m4a`,
`.aac`, and `.wma`.

Video: `.mp4`, `.m4v`, `.mov`, `.webm`, `.avi`, and `.mkv`.

Recognition only selects the appropriate in-window player and MIME type. It does
not imply that every codec inside a container is supported. Playback is limited
to codecs available in the installed WebView2 runtime. For broad compatibility,
convert video to MP4 with H.264 video and AAC audio, or WebM with VP8/VP9 and Opus;
use MP3 or WAV for audio.

Standalone video files in an opened folder are played through Tauri's asset
protocol. The file is granted individually to the protocol scope and the WebView
uses HTTP byte-range requests, so playback and seeking read only the required
parts of large files. There is no 256 MiB in-app video limit and no full-file
Blob copy. Archive entries are not yet streamed this way; they need a separate
archive-backed reader.

Standalone audio currently uses binary IPC and a Blob URL, with the existing
256 MiB safety limit. PCM 16-bit WAV files display a waveform using the same
peak calculation and drawing routine as the game sound-bank player; clicking
the waveform seeks the audio element.

Switching previews pauses and releases the previous native media element's
source URL.
