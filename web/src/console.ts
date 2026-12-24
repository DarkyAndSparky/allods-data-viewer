import type { Api } from "./api";
import { h } from "./dom";
import type { Key } from "./i18n";
import { copyText } from "./shortcuts";
import { save, saved } from "./state";

/** The commands of `adv` (the headings of docs/CLI.md), used for completion and `help`. */
export const ADV_COMMANDS = [
  "anim", "audio export", "audio list", "audio scan", "bev", "blobs", "db geometry", "db texture", "db visual-item", "diff", "bind-coverage", "dump-record",
  "doctor", "extract", "extract-all", "geom glb", "geom info", "geom obj", "info", "list", "loc dump", "pack",
  "search", "tex convert", "tex info", "tree", "verify", "verify-roundtrip", "version-diff",
] as const;

const HISTORY_KEY = "tool.history";
const HISTORY_MAX = 50;
/** Longest report shown; a bigger one would freeze the page (the rest stays in the engine's own output files). */
const OUTPUT_MAX = 200_000;

/** Splits a command line into arguments; "double" and 'single' quotes keep spaces (paths) together. */
export function splitArgs(line: string): string[] {
  const out: string[] = [];
  let cur = "";
  let quote: string | null = null;
  let started = false;
  for (const ch of line) {
    if (quote !== null) {
      if (ch === quote) quote = null;
      else cur += ch;
    } else if (ch === '"' || ch === "'") {
      quote = ch;
      started = true;
    } else if (/\s/.test(ch)) {
      if (cur !== "" || started) out.push(cur);
      cur = "";
      started = false;
    } else {
      cur += ch;
    }
  }
  if (cur !== "" || started) out.push(cur);
  return out;
}

/**
 * `arg` made absolute against `cwd` (".." and "." resolved; "\\" for a Windows-looking path, "/" otherwise).
 * The console has no file system of its own: this is text only, the engine checks the path when the command runs.
 */
export function resolveDir(cwd: string, arg: string): string {
  const win = /^[A-Za-z]:|\\/.test(arg) || /^[A-Za-z]:|\\/.test(cwd);
  const abs = /^([A-Za-z]:|[\\/])/.test(arg);
  const raw = abs || cwd === "" ? arg : `${cwd}/${arg}`;
  const sep = win ? "\\" : "/";
  let head = /^([A-Za-z]:)?[\\/]?/.exec(raw)?.[0] ?? "";
  const rest = raw.slice(head.length);
  head = head.replace(/[\\/]/g, sep);
  if (/^[A-Za-z]:$/.test(head)) head += sep;
  const parts: string[] = [];
  for (const seg of rest.split(/[\\/]+/)) {
    if (seg === "" || seg === ".") continue;
    if (seg === "..") parts.pop();
    else parts.push(seg);
  }
  return head + parts.join(sep);
}

/** True for an argument that names a place relative to the current folder ("data/x.pak", "..\\y"), not a flag or a word. */
export function isRelativePath(arg: string): boolean {
  return !arg.startsWith("-") && !/^([A-Za-z]:|[\\/])/.test(arg) && (/[\\/]/.test(arg) || arg.startsWith("."));
}

/** The commands that start with what was typed (word by word), for the Tab key. */
export function completeCommand(typed: string): string[] {
  const t = typed.replace(/^\s+/, "").replace(/^adv\s+/, "");
  return ADV_COMMANDS.filter((c) => c.startsWith(t) && c !== t);
}

function loadHistory(): string[] {
  try {
    const raw: unknown = JSON.parse(saved(HISTORY_KEY) ?? "[]");
    return Array.isArray(raw) ? raw.filter((x): x is string => typeof x === "string").slice(-HISTORY_MAX) : [];
  } catch {
    return [];
  }
}

/** The console: runs `adv <args>` in-process; keeps the transcript, a history and Tab completion. */
export function consolePanel(api: Api | null, tr: (key: Key) => string): HTMLElement {
  const badge = h("span", { class: "tool-badge writes", text: tr("toolBadgeWrites") });
  const box = h("details", { class: "parts", attrs: { open: "" } }, h("summary", {}, h("span", { text: tr("toolConsoleTitle") }), badge));
  const input = h("input", {
    class: "console-input",
    attrs: { type: "text", placeholder: tr("toolConsolePlaceholder"), "aria-label": tr("toolConsoleTitle"), spellcheck: "false" },
  });
  const run = h("button", { class: "btn", text: tr("toolRun"), attrs: { type: "button" } });
  const clear = h("button", { class: "btn", text: tr("consoleClear"), attrs: { type: "button" } });
  const copy = h("button", { class: "btn", text: tr("consoleCopy"), attrs: { type: "button" } });
  run.disabled = !api;
  const log = h("div", { class: "console-log text", attrs: { role: "log", "aria-live": "polite" } }, h("p", { class: "muted", text: tr("toolConsoleEmpty") }));
  let cwd = "";
  const prompt = h("span", { class: "console-prompt-text", text: "adv>" });
  const showPrompt = (): void => void (prompt.textContent = `${cwd === "" ? "adv" : cwd}>`);
  // The terminal: the history scrolls above, the prompt line stays at its bottom, a click anywhere focuses it.
  const term = h("div", { class: "console-term" }, log, h("div", { class: "console-prompt" }, prompt, input));
  term.addEventListener("click", () => void (getSelection()?.toString() === "" && input.focus()));
  const hint = h("p", { class: "muted compact", text: tr("consoleHint") });
  let history = loadHistory();
  let cursor = history.length;
  let busy = false;
  let abandon: (() => void) | null = null;
  const line = (cls: string, text: string): HTMLElement => h("pre", { class: `console-line ${cls}`, text });
  const append = (...els: HTMLElement[]): void => {
    if (log.firstElementChild?.tagName === "P") log.replaceChildren();
    log.append(...els);
    log.scrollTop = log.scrollHeight;
  };
  const cut = (s: string): string => (s.length > OUTPUT_MAX ? `${s.slice(0, OUTPUT_MAX)}\n${tr("consoleCut")}` : s);
  const remember = (cmd: string): void => {
    history = [...history.filter((x) => x !== cmd), cmd].slice(-HISTORY_MAX);
    cursor = history.length;
    save(HISTORY_KEY, JSON.stringify(history));
  };
  const go = async (): Promise<void> => {
    const cmd = input.value.trim();
    if (busy) return void abandon?.();
    if (!api || cmd === "") return;
    remember(cmd);
    input.value = "";
    append(line("console-cmd", `${prompt.textContent ?? ">"} ${cmd}`));
    const words = splitArgs(cmd);
    if (words[0] === "cd" || words[0] === "pwd") {
      if (words[0] === "cd" && words[1] !== undefined) {
        cwd = resolveDir(cwd, words[1]);
        showPrompt();
      } else append(line("console-out-line", cwd === "" ? tr("consolePwdNone") : cwd));
      return;
    }
    if (cmd === "clear" || cmd === "cls") return void log.replaceChildren();
    if (cmd === "help" || cmd === "?") return append(line("console-out-line", ADV_COMMANDS.map((c) => `adv ${c}`).join("\n")));
    busy = true;
    run.textContent = tr("consoleStopWaiting");
    const pending = line("muted", "…");
    append(pending);
    const stopped = new Promise<null>((done) => {
      abandon = () => done(null);
    });
    try {
      const args = splitArgs(cmd.replace(/^adv\s+/, "")).map((a) => (cwd !== "" && isRelativePath(a) ? resolveDir(cwd, a) : a));
      const r = await Promise.race([api.cliConsole(args), stopped]);
      pending.remove();
      if (r === null) return void append(line("muted", tr("consoleStopped")));
      if (r.stdout.trim() !== "") append(line("console-out-line", cut(r.stdout.trimEnd())));
      if (r.stderr.trim() !== "") append(line("console-err", cut(r.stderr.trimEnd())));
      append(line(r.code === 0 ? "console-ok" : "console-bad", `exit ${r.code}`));
    } catch (e) {
      pending.remove();
      append(line("console-err", String(e)));
    } finally {
      busy = false;
      abandon = null;
      run.textContent = tr("toolRun");
      input.focus();
    }
  };
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      if (!busy) void go();
    }
    else if (e.key === "ArrowUp" && history.length > 0) {
      e.preventDefault();
      cursor = Math.max(0, cursor - 1);
      input.value = history[cursor] ?? "";
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      cursor = Math.min(history.length, cursor + 1);
      input.value = history[cursor] ?? "";
    } else if (e.key === "Tab" && !e.shiftKey && input.value !== "") {
      e.preventDefault();
      const found = completeCommand(input.value);
      if (found.length === 1) input.value = `adv ${found[0]} `.replace(/^adv /, "");
      else if (found.length > 1) append(line("muted", found.join("   ")));
    } else if (e.key === "Escape") input.value = "";
    else if (e.ctrlKey && e.key.toLowerCase() === "l") {
      e.preventDefault();
      log.replaceChildren();
    }
  });
  run.addEventListener("click", () => void go());
  clear.addEventListener("click", () => log.replaceChildren());
  copy.addEventListener("click", () => void copyText(log.innerText || log.textContent || ""));
  box.append(h("div", { class: "tool-row" }, run, clear, copy), term, hint);
  return box;
}
