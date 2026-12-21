import { h } from "./dom";
import { paged } from "./paging";

export type DiffKind = "added" | "removed" | "changed";
export interface DiffEntry {
  path: string;
  kind: DiffKind;
}

/** A folder (or archive) of the tree of differences, with the counts of differing files below it. */
export interface DNode {
  name: string;
  path: string;
  added: number;
  removed: number;
  changed: number;
  kids: Map<string, DNode>;
  files: DiffEntry[];
}

const node = (name: string, path: string): DNode => ({ name, path, added: 0, removed: 0, changed: 0, kids: new Map(), files: [] });

/** Builds the tree of folders from the flat list of differing files. */
export function buildTree(entries: DiffEntry[]): DNode {
  const root = node("", "");
  for (const e of entries) {
    const parts = e.path.split("/");
    let cur = root;
    cur[e.kind]++;
    for (let i = 0; i < parts.length - 1; i++) {
      const name = parts[i] ?? "";
      let next = cur.kids.get(name);
      if (!next) {
        next = node(name, parts.slice(0, i + 1).join("/"));
        cur.kids.set(name, next);
      }
      next[e.kind]++;
      cur = next;
    }
    cur.files.push(e);
  }
  return root;
}

/** The number of differing files below a node. */
export const total = (n: DNode): number => n.added + n.removed + n.changed;

/** A CSV text of differing files: `kind,path`, one per line, paths quoted. */
export function toCsv(entries: DiffEntry[]): string {
  const q = (s: string): string => `"${s.replaceAll('"', '""')}"`;
  return ["kind,path", ...entries.map((e) => `${e.kind},${q(e.path)}`)].join("\n") + "\n";
}

/** Files of one folder shown at a time. */
const FILE_PAGE = 300;
const SIGN: Record<DiffKind, string> = { added: "+", removed: "\u2212", changed: "~" };

/** Renders the tree lazily: the children of a folder are built when it is opened. */
export function renderTree(root: DNode, more: (left: number) => string, pick: (path: string, isFile: boolean) => void): HTMLElement {
  const fileRow = (f: DiffEntry): HTMLElement => {
    const row = h("div", { class: `dt-file dt-${f.kind}`, text: `${SIGN[f.kind]} ${f.path.slice(f.path.lastIndexOf("/") + 1)}` });
    row.addEventListener("click", () => pick(f.path, true));
    return row;
  };
  const label = (n: DNode): string => `${n.name}  +${n.added} \u2212${n.removed} ~${n.changed}`;
  const go = (path: string, file = false): HTMLButtonElement => {
    const b = h("button", { class: "btn icon", text: "\u2197", attrs: { type: "button" } });
    b.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopPropagation();
      pick(path, file);
    });
    return b;
  };
  const build = (n: DNode): HTMLElement => {
    const d = h("details", { class: "dt-node" }, h("summary", {}, h("span", { class: "mono", text: label(n) }), go(n.path)));
    let filled = false;
    d.addEventListener("toggle", () => {
      if (!d.open || filled) return;
      filled = true;
      const kids = [...n.kids.values()].sort((x, y) => total(y) - total(x) || x.name.localeCompare(y.name));
      d.append(...kids.map(build));
      if (n.files.length > 0) d.append(paged(n.files, FILE_PAGE, fileRow, more));
    });
    return d;
  };
  return h("div", { class: "dt" }, ...[...root.kids.values()].sort((x, y) => total(y) - total(x) || x.name.localeCompare(y.name)).map(build), ...root.files.map((f) => h("div", { class: `dt-file dt-${f.kind}`, text: `${SIGN[f.kind]} ${f.path}` })));
}
