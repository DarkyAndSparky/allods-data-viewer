import { h } from "./dom";
import type { Ui } from "./ctx";
import { toAppError } from "./api";

let box: HTMLDialogElement | null = null;

/** Rows of the tab-separated output of `adv proc list`: process id and name. */
export function parseProcs(text: string): Array<{ pid: string; name: string }> {
  return text.split("\n").filter((l) => l.includes("\t")).map((l) => {
    const [pid = "", name = ""] = l.split("\t");
    return { pid, name };
  });
}

/** The module names of `adv proc modules` (the third column). */
export function parseModuleNames(text: string): string[] {
  return text.split("\n").map((l) => l.split("\t")[2] ?? "").filter((n) => n !== "");
}

/**
 * Ctrl+Shift+M: look at the memory of a running program, read only. Every button runs an
 * `adv proc ...` command through the console engine, so the window can do nothing the
 * command line cannot, and nothing is ever written into the process.
 */
export function showProcPanel(ui: Pick<Ui, "host" | "tr" | "api">): void {
  if (!ui.api) return;
  const api = ui.api;
  box?.remove();
  const btn = (label: Parameters<Ui["tr"]>[0]): HTMLButtonElement => h("button", { class: "btn", text: ui.tr(label), attrs: { type: "button" } });
  const input = (ph: string): HTMLInputElement => h("input", { class: "proc-in", attrs: { type: "text", placeholder: ph, spellcheck: "false" } });
  const filter = input(ui.tr("procFilter"));
  const refresh = btn("procRefresh");
  const list = h("div", { class: "hit-list proc-list" });
  const status = h("p", { class: "muted", attrs: { role: "status" } });
  const out = h("pre", { class: "proc-out" });
  const modSel = h("select", { attrs: { "aria-label": ui.tr("procModule") } });
  const minidump = h("input", { attrs: { type: "checkbox" } });
  const grep = input(ui.tr("procGrep"));
  const addr = input("0x…");
  const size = input("256");
  const actions = h("div", { class: "prop-form" });
  let pid = "";
  const run = async (args: string[]): Promise<string> => {
    status.textContent = ui.tr("loading");
    try {
      const r = await api.cliConsole(["proc", ...args]);
      status.textContent = r.code === 0 ? "" : r.stderr.trim();
      return r.stdout;
    } catch (e) {
      status.textContent = toAppError(e).detail;
      return "";
    }
  };
  const show = async (args: string[]): Promise<void> => { out.textContent = await run(args); };
  const act = (label: Parameters<Ui["tr"]>[0], args: () => string[]): HTMLButtonElement => {
    const b = btn(label);
    b.addEventListener("click", () => { if (pid) void show(args()); });
    return b;
  };
  const choose = async (p: string): Promise<void> => {
    pid = p;
    actions.hidden = false;
    out.textContent = "";
    const names = parseModuleNames(await run(["modules", p]));
    modSel.replaceChildren(h("option", { text: ui.tr("procAll"), attrs: { value: "" } }), ...names.map((n) => h("option", { text: n, attrs: { value: n } })));
  };
  const load = async (): Promise<void> => {
    const q = filter.value.trim();
    const procs = parseProcs(await run(q ? ["list", "--name", q] : ["list"]));
    list.replaceChildren(...procs.map((p) => {
      const b = h("button", { class: "node file", attrs: { type: "button" } }, h("span", { class: "name", text: p.name }), h("span", { class: "meta", text: p.pid }));
      b.addEventListener("click", () => void choose(p.pid));
      return b;
    }));
  };
  const dump = btn("procDump");
  dump.addEventListener("click", () => {
    if (!pid) return;
    const a = ["dump", pid, ...(modSel.value ? ["--module", modSel.value] : ["--all"]), ...(minidump.checked ? ["--minidump"] : [])];
    void show(a);
  });
  actions.hidden = true;
  actions.append(
    act("procModules", () => ["modules", pid]), act("procRegions", () => ["regions", pid, "--readable"]), act("procThreads", () => ["threads", pid]),
    act("procStack", () => ["stack", pid]), grep, act("procStrings", () => ["strings", pid, ...(grep.value.trim() ? ["--grep", grep.value.trim()] : [])]),
    addr, size, act("procRead", () => ["read", pid, addr.value.trim() || "0", size.value.trim() || "256"]),
    modSel, h("label", {}, minidump, h("span", { text: ui.tr("procMinidump") })), dump);
  const dialog = h("dialog", { class: "quick" }, h("h2", { text: ui.tr("procTitle") }), h("p", { class: "muted", text: ui.tr("procNote") }),
    h("div", { class: "prop-form" }, filter, refresh), status, list, actions, out);
  refresh.addEventListener("click", () => void load());
  filter.addEventListener("keydown", (e) => { if (e.key === "Enter") { e.preventDefault(); void load(); } });
  dialog.addEventListener("click", (e) => { if (e.target === dialog) dialog.close(); });
  dialog.addEventListener("close", () => dialog.remove());
  ui.host.append(dialog);
  box = dialog;
  dialog.showModal();
  void load();
  filter.focus();
}
