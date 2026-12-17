import { toAppError, type Api } from "./api";
const NL = String.fromCharCode(10);
import { h } from "./dom";
import type { Key } from "./i18n";
import { save, saved } from "./state";

/** What the Tools panels need: the api facade and nothing else. */
interface ToolsUi {
  api: Api | null;
  tr(key: Key): string;
  /** Subscribes to the progress events of one tool (the `emit_progress` id); a no-op outside the app. */
  onProgress(
    toolId: string,
    handler: (p: { tool: string; done: number; total: number; note: string }) => void,
  ): Promise<void>;
}

/**
 * A long operation panel: the inputs, Run and Cancel, a progress bar and the report.
 * The engine lives in `adv_session::tools`; progress arrives as `tool-progress` events.
 *
 * `writes` says whether the operation creates new files on disk (Unpack, Pack) or only reads
 * (Verify, Round trip, which works on a throwaway copy) — shown as a badge next to the title, so
 * the tools here that can write new files are not visually identical to the ones that cannot
 * touch anything on disk.
 */
function jobPanel(
  ui: ToolsUi,
  title: Key,
  toolId: string,
  writes: boolean,
  run: (api: NonNullable<ToolsUi["api"]>) => Promise<{ lines: string[]; cancelled: boolean }>,
  ...inputs: HTMLElement[]
): HTMLElement {
  const badge = h("span", {
    class: `tool-badge ${writes ? "writes" : "safe"}`,
    text: ui.tr(writes ? "toolBadgeWrites" : "toolBadgeSafe"),
  });
  const box = h(
    "details",
    { class: "parts", attrs: { open: "" } },
    h("summary", {}, h("span", { text: ui.tr(title) }), badge),
  );
  const runBtn = h("button", { class: "btn", text: ui.tr("toolRun"), attrs: { type: "button" } });
  const cancelBtn = h("button", { class: "btn", text: ui.tr("toolCancel"), attrs: { type: "button", hidden: "" } });
  const pauseBtn = h("button", { class: "btn", text: ui.tr("toolPause"), attrs: { type: "button", hidden: "" } });
  let paused = false;
  pauseBtn.addEventListener("click", () => {
    void (paused ? ui.api?.toolResume() : ui.api?.toolPause());
    paused = !paused;
    pauseBtn.textContent = ui.tr(paused ? "toolResume" : "toolPause");
  });
  const bar = h("progress", { attrs: { max: "100", value: "0", hidden: "" } }) as HTMLProgressElement;
  const label = h("span", { class: "muted" });
  const report = h("div", { class: "doctor-report" });
  const busy = (): void => {
    runBtn.disabled = true;
    cancelBtn.removeAttribute("hidden");
    pauseBtn.removeAttribute("hidden");
    bar.removeAttribute("hidden");
    report.replaceChildren();
  };
  const done = (lines: string[], cancelled: boolean, error: string | null): void => {
    runBtn.disabled = false;
    cancelBtn.setAttribute("hidden", "");
    pauseBtn.setAttribute("hidden", "");
    paused = false;
    pauseBtn.textContent = ui.tr("toolPause");
    bar.setAttribute("hidden", "");
    label.textContent = "";
    if (error !== null) {
      report.replaceChildren(h("p", { class: "muted", text: error }));
      return;
    }
    report.replaceChildren(
      ...lines.map((l) => h("div", { class: "tool-row" }, h("span", { class: "mono", text: l }))),
    );
    if (cancelled) report.prepend(h("p", { class: "muted", text: ui.tr("toolCancelled") }));
  };
  runBtn.addEventListener("click", () => {
    if (!ui.api) return;
    busy();
    run(ui.api).then(
      (r) => done(r.lines, r.cancelled, null),
      (e) => done([], false, String(toAppError(e).detail)),
    );
  });
  cancelBtn.addEventListener("click", () => void ui.api?.toolCancel());
  void ui.onProgress(toolId, (p) => {
    bar.max = p.total;
    bar.value = p.done;
    label.textContent = `${p.done}/${p.total} ${p.note}`;
  });
  box.append(h("div", { class: "tool-row" }, ...inputs, runBtn, cancelBtn, pauseBtn), h("div", { class: "tool-row" }, bar, label), report);
  return box;
}

/** The console panel: `adv <args>` runs in-process, the report is listed below. */
function consolePanel(api: Api | null, tr: (key: Key) => string): HTMLElement {
  const badge = h("span", { class: "tool-badge writes", text: tr("toolBadgeWrites") });
  const box = h(
    "details",
    { class: "parts", attrs: { open: "" } },
    h("summary", {}, h("span", { text: tr("toolConsoleTitle") }), badge),
  );
  const input = h("input", {
    class: "path",
    attrs: { type: "text", placeholder: tr("toolConsolePlaceholder"), "aria-label": tr("toolConsoleTitle"), spellcheck: "false" },
  });
  const run = h("button", { class: "btn", text: tr("toolRun"), attrs: { type: "button" } });
  run.disabled = !api;
  const out = h("pre", { class: "text console-out", text: tr("toolConsoleEmpty") });
  const go = (): void => {
    if (!api) return;
    const line = input.value.trim();
    if (line === "") return;
    const args = line.split(/\s+/);
    out.textContent = "…";
    api
      .cliConsole(args)
      .then((r) => {
        const text = [r.stdout, r.stderr].filter((x) => x.trim() !== "").join("--- stderr ---")
        out.textContent = `exit ${r.code}` + NL + text;
      })
      .catch((e) => {
        out.textContent = String(e);
      });
  };
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") go();
  });
  run.addEventListener("click", go);
  box.append(h("div", { class: "tool-row" }, input, run), out);
  return box;
}

/** The wired tools of the workbench, grouped the way `toolsPane` lays them out. */
export interface WiredTools {
  unpack: HTMLElement;
  verify: HTMLElement;
  pack: HTMLElement;
  roundtrip: HTMLElement;
  console: HTMLElement;
}

/** The wired tools of the workbench: unpack, verify CRCs, pack, round trip and the console. */
export function wiredTools(api: Api | null, tr: (key: Key) => string, onProgress: ToolsUi["onProgress"]): WiredTools {
  const ui: ToolsUi = { api, tr, onProgress };
  const pakPath = h("input", {
    class: "path",
    attrs: { type: "text", placeholder: tr("toolUnpackPath"), "aria-label": tr("toolUnpackPath"), spellcheck: "false" },
  });
  const outPath = h("input", {
    class: "path",
    attrs: { type: "text", placeholder: tr("toolUnpackOutput"), "aria-label": tr("toolUnpackOutput"), spellcheck: "false" },
  });
  pakPath.value = saved("tool.pak") ?? "";
  outPath.value = saved("tool.out") ?? "";
  const unpack = jobPanel(
    ui,
    "toolUnpack",
    "unpack",
    true,
    async (api2) => {
      save("tool.pak", pakPath.value);
      save("tool.out", outPath.value);
      return api2.toolExtractAll(pakPath.value.trim(), outPath.value.trim());
    },
    pakPath,
    outPath,
  );
  const verifyPath = h("input", {
    class: "path",
    attrs: { type: "text", placeholder: tr("toolVerifyPath"), "aria-label": tr("toolVerifyPath"), spellcheck: "false" },
  });
  verifyPath.value = saved("tool.verify") ?? "";
  const verify = jobPanel(
    ui,
    "toolVerify",
    "verify",
    false,
    async (api2) => {
      save("tool.verify", verifyPath.value);
      return api2.toolVerify(verifyPath.value.trim());
    },
    verifyPath,
  );
  const packFolder = h("input", {
    class: "path",
    attrs: { type: "text", placeholder: tr("toolPackFolder"), "aria-label": tr("toolPackFolder"), spellcheck: "false" },
  });
  const packSource = h("input", {
    class: "path",
    attrs: { type: "text", placeholder: tr("toolPackSource"), "aria-label": tr("toolPackSource"), spellcheck: "false" },
  });
  const packOutput = h("input", {
    class: "path",
    attrs: { type: "text", placeholder: tr("toolPackOutput"), "aria-label": tr("toolPackOutput"), spellcheck: "false" },
  });
  const pack = jobPanel(
    ui,
    "toolRepack",
    "pack",
    true,
    async (api2) => {
      return api2.toolPack(packFolder.value.trim(), packSource.value.trim(), packOutput.value.trim());
    },
    packFolder,
    packSource,
    packOutput,
  );
  const rtPath = h("input", {
    class: "path",
    attrs: { type: "text", placeholder: tr("toolRoundtripPath"), "aria-label": tr("toolRoundtripPath"), spellcheck: "false" },
  });
  const roundtrip = jobPanel(
    ui,
    "toolRoundtrip",
    "roundtrip",
    false,
    async (api2) => api2.toolRoundtrip(rtPath.value.trim()),
    rtPath,
  );
  const console = consolePanel(api, tr);
  return { unpack, verify, pack, roundtrip, console };
}
