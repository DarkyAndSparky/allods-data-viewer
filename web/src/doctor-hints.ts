import type { Key } from "./i18n";

/** A plain-words explanation for a doctor check that is not "ok"; `null` when there is nothing to add. */
export function doctorHint(check: string, status: string): Key | null {
  if (status === "ok") return null;
  switch (check) {
    case "vgmstream": return "hintVgmstream";
    case "packs": return "hintPacks";
    case "game-version": return "hintGameVersion";
    case "folder": return "hintFolder";
    default: return null;
  }
}

/** What the status word itself means. */
export function statusHelp(status: string): Key | null {
  if (status === "warn") return "statusWarnHelp";
  if (status === "fail") return "statusFailHelp";
  if (status === "ok") return "statusOkHelp";
  return null;
}
