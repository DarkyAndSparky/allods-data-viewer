/** Peaks of a 16-bit PCM WAV file: `buckets` pairs of lowest and highest sample (mixed channels). */
export function wavePeaks(wav: ArrayBuffer, buckets: number): Array<[number, number]> {
  const v = new DataView(wav);
  if (v.byteLength < 44 || v.getUint32(0, false) !== 0x52494646 || v.getUint32(8, false) !== 0x57415645) return [];
  let channels = 0;
  let bits = 0;
  let at = 12;
  while (at + 8 <= v.byteLength) {
    const id = v.getUint32(at, false);
    const len = v.getUint32(at + 4, true);
    const body = at + 8;
    if (id === 0x666d7420 && body + 16 <= v.byteLength) {
      channels = v.getUint16(body + 2, true);
      bits = v.getUint16(body + 14, true);
    } else if (id === 0x64617461) {
      if (channels === 0 || bits !== 16) return [];
      const end = Math.min(v.byteLength, body + len);
      const frames = Math.floor((end - body) / (channels * 2));
      if (frames === 0) return [];
      const n = Math.max(1, Math.min(buckets, frames));
      const out: Array<[number, number]> = Array.from({ length: n }, () => [32767, -32768] as [number, number]);
      for (let f = 0; f < frames; f++) {
        const slot = out[Math.floor((f * n) / frames)] as [number, number];
        for (let c = 0; c < channels; c++) {
          const s = v.getInt16(body + (f * channels + c) * 2, true);
          if (s < slot[0]) slot[0] = s;
          if (s > slot[1]) slot[1] = s;
        }
      }
      return out;
    }
    at = body + len + (len & 1);
  }
  return [];
}
