import { saved, save } from "./state";

const KEY = "adv.workDir";

/** The part of the backend that keeps the work folder in a file next to the program (shared with the CLI). */
export interface WorkDirBackend {
  workDirGet: () => Promise<{ dir: string; source: string }>;
  workDirSet: (dir: string) => Promise<void>;
}

let backend: WorkDirBackend | null = null;

/** The work folder ("" when none): copies and exports go there, never next to the originals. */
export function workDir(): string {
  return saved(KEY) ?? "";
}

/** Sets the folder here and, when a backend is attached, in the file the console and `adv` read. */
export function setWorkDir(dir: string): void {
  save(KEY, dir);
  if (backend) void backend.workDirSet(dir).catch(() => undefined);
}

/**
 * Joins the app to the folder shared with the command line. A folder saved by `adv work set` (or
 * `ADV_WORK_DIR`) wins; when the file has none, a folder chosen earlier in Settings is written to it.
 */
export async function attachWorkDir(api: WorkDirBackend): Promise<void> {
  backend = api;
  try {
    const shared = await api.workDirGet();
    if (shared.source === "default") {
      const local = workDir();
      if (local !== "") await api.workDirSet(local);
    } else {
      save(KEY, shared.dir);
    }
  } catch {
    /* the folder stays what Settings holds */
  }
}

/** `name` inside the work folder with the separator the folder uses; the bare name when none is set. */
export function inWorkDir(name: string): string {
  const dir = workDir();
  if (dir === "") return name;
  return `${dir}${/[\\/]$/.test(dir) ? "" : dir.includes("\\") ? "\\" : "/"}${name}`;
}
