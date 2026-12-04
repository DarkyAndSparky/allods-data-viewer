/** MIME type of the sound the backend sent: a WAV file starts with `RIFF`, an MP3 file with an ID3 tag or a frame sync. */
export function soundMime(bytes: ArrayBuffer): string {
  const b = Array.from(new Uint8Array(bytes, 0, Math.min(4, bytes.byteLength)));
  if (b.length >= 4 && b[0] === 0x52 && b[1] === 0x49 && b[2] === 0x46 && b[3] === 0x46) return "audio/wav";
  const id3 = b.length >= 3 && b[0] === 0x49 && b[1] === 0x44 && b[2] === 0x33;
  const sync = b.length >= 2 && b[0] === 0xff && ((b[1] ?? 0) & 0xe0) === 0xe0;
  return id3 || sync ? "audio/mpeg" : "audio/wav";
}
