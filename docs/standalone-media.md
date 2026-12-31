# Standalone audio and video previews

Ordinary media files are played inside the application window by the native HTML
`audio` and `video` elements. The bytes are read through the current session, so
the same path works for loose files and decoded entries inside supported archives.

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
to codecs available in the installed WebView2 runtime. The player reports an
error when the runtime cannot decode a file. For broad compatibility, convert
video to MP4 with H.264 video and AAC audio, or WebM with VP8/VP9 and Opus; use
MP3 or WAV for audio.

The desktop command returns binary IPC data rather than a JSON array. The 256 MiB
limit is checked against loose-file metadata or the decoded archive-entry size
before the buffer is allocated; a file that exceeds the limit is rejected
without first loading its contents into memory. This keeps the preview bounded
and avoids opening an external application. Switching previews pauses and
releases the previous native media element's source URL.
