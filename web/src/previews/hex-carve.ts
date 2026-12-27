import { toAppError, type Api, type CarvedFile } from "../api";
import type { Key } from "../i18n";
import { h } from "../dom";

type Tr = (key: Key) => string;

export interface CarveEnv {
  path: string;
  api: Api;
  tr: Tr;
  jump(offset: number, length: number): void;
  /** Asks for a destination file; null when the person cancels or no dialog exists. */
  saveTo?: (defaultName: string) => Promise<string | null>;
}

const hexOf = (n: number): string => `0x${n.toString(16).toUpperCase().padStart(8, "0")}`;

/** The default file name of one found piece: `<entry>_<offset>.<ext>`. */
export function carveName(path: string, c: CarvedFile): string {
  const base = (path.split(/[\\/]/).pop() ?? "piece").replace(/\.[^.]*$/, "");
  return `${base}_${c.offset.toString(16)}.${c.ext || "bin"}`;
}

/** "Find embedded files": lists signatures with their lengths, jump and save for each piece. */
export function carvePanel(env: CarveEnv): HTMLElement {
  const { tr } = env;
  const status = h("p", { class: "muted" });
  const rows = h("div", { class: "hx-hits" });
  const go = h("button", { class: "btn", text: tr("hexCarveFind"), attrs: { type: "button", title: tr("hexCarveHint") } });
  let running = false;

  const saveOne = async (c: CarvedFile): Promise<void> => {
    try {
      const dest = await env.saveTo?.(carveName(env.path, c));
      if (!dest) return;
      const n = await env.api.hexSaveRange(env.path, c.offset, c.len, dest);
      status.textContent = `${tr("hexCarveSaved")}: ${dest} (${n.toLocaleString()} B)`;
    } catch (e) {
      status.textContent = `${tr("hexReadFailed")}: ${toAppError(e).detail}`;
    }
  };

  go.addEventListener("click", () => {
    if (running) return;
    running = true;
    go.disabled = true;
    rows.replaceChildren();
    status.textContent = tr("hexStructureLoading");
    env.api
      .hexCarve(env.path)
      .then((found) => {
        status.textContent = found.length === 0 ? tr("hexCarveNone") : `${tr("hexSearchFound")}: ${found.length}`;
        for (const c of found) {
          const jump = h("button", {
            class: "btn hx-hit",
            text: `${hexOf(c.offset)}  +${c.len.toLocaleString()}  ${c.name} (.${c.ext})${c.exact ? "" : " ~"}`,
            attrs: { type: "button", title: `${tr("hexSearchJump")}: ${hexOf(c.offset)}${c.exact ? "" : ` · ${tr("hexCarveApprox")}`}` },
          });
          jump.addEventListener("click", () => env.jump(c.offset, c.len));
          const save = h("button", { class: "btn", text: tr("hexCarveSave"), attrs: { type: "button" } });
          save.disabled = !env.saveTo;
          save.addEventListener("click", () => void saveOne(c));
          rows.append(h("div", { class: "hx-carve-row" }, jump, save));
        }
      })
      .catch((e: unknown) => {
        status.textContent = `${tr("hexReadFailed")}: ${toAppError(e).detail}`;
      })
      .finally(() => {
        running = false;
        go.disabled = false;
      });
  });
  return h("section", {}, h("h4", { text: tr("hexCarveTitle") }), go, status, rows);
}
