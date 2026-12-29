/** A small memory of finished thumbnails, so a folder that was seen before opens at once. */
export interface Cached {
  data: ArrayBuffer;
  mime: string;
}

const LIMIT = 400;
const MAX_BYTES = 300_000;
const cache = new Map<string, Cached>();

/** The picture of an earlier visit, if there is one; reading it makes it the newest. */
export function cachedThumb(key: string): Cached | undefined {
  const hit = cache.get(key);
  if (hit) {
    cache.delete(key);
    cache.set(key, hit);
  }
  return hit;
}

/** Remembers a picture (only small ones, at most 400, the oldest go first). */
export function rememberThumb(key: string, data: ArrayBuffer, mime: string): void {
  if (data.byteLength > MAX_BYTES) return;
  cache.delete(key);
  cache.set(key, { data, mime });
  while (cache.size > LIMIT) {
    const oldest = cache.keys().next().value;
    if (oldest === undefined) break;
    cache.delete(oldest);
  }
}

/** Forgets everything (a test helper; the key of a thumbnail holds the opened data's name). */
export function clearThumbs(): void {
  cache.clear();
}
