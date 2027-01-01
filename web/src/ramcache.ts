const RAM_BUDGET = 256 * 1024 * 1024;
const ram = new Map<string, ArrayBuffer>();
let ramBytes = 0;

/** Forgets everything; called whenever a client is opened, so the same path never returns the sound of another one. */
export function clearCache(): void {
  ram.clear();
  ramBytes = 0;
}

/** Sounds and the sound of videos that were opened stay in memory (up to 256 MiB, oldest out first), so playing them again does not wait for the archive. A copy is returned: decoding takes the buffer it is given. */
export async function cached(key: string, load: () => Promise<ArrayBuffer>): Promise<ArrayBuffer> {
  const hit = ram.get(key);
  if (hit) {
    ram.delete(key);
    ram.set(key, hit);
    return hit.slice(0);
  }
  const buf = await load();
  if (buf.byteLength <= RAM_BUDGET / 4 && !ram.has(key)) {
    ram.set(key, buf.slice(0));
    ramBytes += buf.byteLength;
    for (const [k, v] of ram) {
      if (ramBytes <= RAM_BUDGET) break;
      ram.delete(k);
      ramBytes -= v.byteLength;
    }
  }
  return buf;
}
