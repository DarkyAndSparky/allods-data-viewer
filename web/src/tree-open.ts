import { saved, save } from "./state";

const MAX_OPEN = 300;
const key = (root: string): string => `tree.open.${root}`;

/** The folders of the tree that were open the last time, for one opened root. */
export function openFolders(root: string): Set<string> {
  try {
    const list: unknown = JSON.parse(saved(key(root)) ?? "[]");
    return new Set(Array.isArray(list) ? list.filter((p): p is string => typeof p === "string").slice(0, MAX_OPEN) : []);
  } catch {
    return new Set();
  }
}

/** Remembers that a folder was opened or closed (the newest MAX_OPEN stay). */
export function rememberFolder(root: string, path: string, open: boolean): void {
  const set = openFolders(root);
  set.delete(path);
  if (open) set.add(path);
  save(key(root), JSON.stringify([...set].slice(-MAX_OPEN)));
}
