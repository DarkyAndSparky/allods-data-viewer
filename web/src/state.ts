/** Reads a string from localStorage; `null` when it is not there or storage is blocked. */
export function saved(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}

/** Writes a string to localStorage; storage may be unavailable, the app works without it. */
export function save(key: string, value: string): void {
  try {
    localStorage.setItem(key, value);
  } catch {
    /* storage can be unavailable; the app works without it */
  }
}
