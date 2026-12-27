import type { Api } from "./api";
import { h } from "./dom";
import type { Key } from "./i18n";
import { copyText } from "./shortcuts";
import { save, saved } from "./state";

import { ADV_COMMANDS, completeLine, helpFor, shellArgs } from "./console-help";
import { recentPaths } from "./shortcuts";

export { ADV_COMMANDS };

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
  // "?" as in a router's CLI: what the command is, its usage and examples (or the commands that continue what is typed)
  const explain = async (text: string): Promise<void> => {
    if (!api) return;
    const run = async (args: string[]): Promise<string> => {
      const r = await api.cliConsole(args);
      return r.stdout !== "" ? r.stdout : r.stderr;
    };
    try {
      append(line("console-out-line", await helpFor(text, splitArgs, run, { examples: tr("consoleExamples"), none: tr("consoleNoCommand") })));
    } catch (e) {
      append(line("console-err", String(e)));
    }
  };
  const places = (): string[] => {
    const typed = history.flatMap((c) => splitArgs(c)).filter((a) => /^([A-Za-z]:|[\\/])/.test(a));
    return [...new Set([...(cwd === "" ? [] : [cwd]), ...recentPaths(), ...typed])];
  };
  // Tab on a path: the folders and archives that exist on disk (the same completion as the path box)
  const diskComplete = async (typed: string): Promise<void> => {
    if (!api) return;
    const m = /^(.*?)(\S*)$/.exec(typed);
    const head = m?.[1] ?? "";
    const tok = (m?.[2] ?? "").replace(/^["']/, "");
    // after --entry (also --entry-a, --entry-b): the names inside the archive named earlier in the line
    const before = splitArgs(head);
    const wantsEntry = /^--entry(-[ab])?$/.test(before[before.length - 1] ?? "");
    const archive = [...before].reverse().find((w) => /\.(pak|zip)$/i.test(w));
    if (wantsEntry && archive !== undefined) {
      let names: string[] = [];
      try {
        names = await api.completeEntry(isRelativePath(archive) && cwd !== "" ? resolveDir(cwd, archive) : archive, tok);
      } catch {
        return;
      }
      if (names.length === 0 || input.value !== typed) return;
      const quote = (x: string): string => (/\s/.test(x) ? `"${x}"` : x);
      if (names.length === 1) input.value = `${head}${quote(names[0] ?? "")} `;
      else {
        let p = names[0] ?? "";
        for (const f of names) while (!f.toLowerCase().startsWith(p.toLowerCase())) p = p.slice(0, -1);
        input.value = `${head}${quote(p)}`.replace(/"$/, "");
        append(line("muted", names.join("   ")));
      }
      return;
    }
    if (tok === "" && !/^\s*(adv\s+)?cd\s*$/.test(head)) return;
    const full = tok !== "" && !isRelativePath(tok) ? tok : cwd === "" ? tok : resolveDir(cwd, tok === "" ? "." : tok) + (/[\\/]$/.test(tok) || tok === "" ? (cwd.includes("\\") ? "\\" : "/") : "");
    let found: string[] = [];
    try {
      found = await api.completePath(full);
    } catch {
      return;
    }
    if (found.length === 0 || input.value !== typed) return;
    const q = (x: string): string => (/\s/.test(x) ? `"${x}"` : x);
    if (found.length === 1) input.value = `${head}${q(found[0] ?? "")}${(found[0] ?? "").match(/[\\/]$/) ? "" : " "}`;
    else {
      let p = found[0] ?? "";
      for (const f of found) while (!f.startsWith(p)) p = p.slice(0, -1);
      input.value = `${head}${q(p)}`.replace(/"$/, "");
      append(line("muted", found.join("   ")));
    }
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
    const asked = /^(help|man|\?)(\s+(.*))?$/.exec(cmd);
    const trailing = /^(.*?)\s*\?$/.exec(cmd);
    if (asked !== null || trailing !== null) return void (await explain(asked !== null ? (asked[3] ?? "") : (trailing?.[1] ?? "")));
    busy = true;
    run.textContent = tr("consoleStopWaiting");
    const pending = line("muted", "…");
    append(pending);
    const stopped = new Promise<null>((done) => {
      abandon = () => done(null);
    });
    try {
      const typed = splitArgs(cmd.replace(/^adv\s+/, ""));
      const shell = shellArgs(typed, cwd);
      // a shell word takes bare names ("copy a.txt b.txt") from the current folder too
      const args = (shell ?? typed).map((a, i) => (cwd !== "" && (isRelativePath(a) || (shell !== undefined && i >= 2 && !a.startsWith("-") && !/^([A-Za-z]:|[\\/])/.test(a))) ? resolveDir(cwd, a) : a));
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
      const before = input.value;
      const r = completeLine(input.value, places());
      input.value = r.line;
      if (r.options.length > 1) append(line("muted", r.options.join("   ")));
      else if (r.line === before) void diskComplete(before);
    } else if (e.key === "?" && !e.ctrlKey && !e.metaKey) {
      // like a router: "?" explains what is typed so far and leaves the line as it is
      e.preventDefault();
      append(line("console-cmd", `${prompt.textContent ?? ">"} ${input.value}?`));
      void explain(input.value);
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
