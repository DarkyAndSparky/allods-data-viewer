import { saved, save } from "./state";

const KEY = "adv.workDir";

/** The work folder chosen in Settings ("" when none): copies and exports go there, never next to the originals. */
export function workDir(): string {
  return saved(KEY) ?? "";
}

export function setWorkDir(dir: string): void {
  save(KEY, dir);
}

/** `name` inside the work folder with the separator the folder uses; the bare name when none is set. */
export function inWorkDir(name: string): string {
  const dir = workDir();
  if (dir === "") return name;
  return `${dir}${/[\\/]$/.test(dir) ? "" : dir.includes("\\") ? "\\" : "/"}${name}`;
}
