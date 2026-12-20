import type { Ui } from "./ctx";
import { joinPath } from "./paths";

/** The name next to `current` in `names` (delta -1 or 1); stays on the ends, `null` when `current` is not listed. */
export function neighbour(names: string[], current: string, delta: -1 | 1): string | null {
  const i = names.indexOf(current);
  if (i < 0) return null;
  return names[Math.min(names.length - 1, Math.max(0, i + delta))] ?? null;
}

/** Opens the previous (-1) or next (1) file of the folder of the file on show. */
export async function stepFile(ui: Pick<Ui, "api" | "selected" | "select">, delta: -1 | 1): Promise<void> {
  const cur = ui.selected;
  if (!ui.api || cur === "") return;
  const cut = cur.lastIndexOf("/");
  const dir = cut < 0 ? "" : cur.slice(0, cut);
  const name = cut < 0 ? cur : cur.slice(cut + 1);
  const items = await ui.api.listDir(dir);
  const next = neighbour(items.filter((i) => !i.is_dir).map((i) => i.name), name, delta);
  if (next !== null && next !== name) await ui.select(joinPath(dir, next));
}
