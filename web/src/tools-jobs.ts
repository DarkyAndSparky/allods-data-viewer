import { toAppError, type Api } from "./api";
import { h } from "./dom";
import type { Key } from "./i18n";
import { save, saved } from "./state";

/** What the Tools panels need: the api facade and nothing else. */
interface ToolsUi {
  api: Api | null;
  tr(key: Key): string;
  /** Subscribes to progress events; a no-op outside the app. */
  onProgress(
    handler: (p: { tool: string; done: number; total: number; note: string }) => void,
  ): Promise<void>;
}

/**
 * A long operation panel: the inputs, Run and Cancel, a progress bar and the report.
 * The engine lives in `adv_session::tools`; progress arrives as `tool-progress` events.
 */
function jobPanel(
  ui: ToolsUi,
  title: Key,
  run: (api: NonNullable<ToolsUi["api"]>) => Promise<{ lines: string[]; cancelled: boolean }>,
  ...inputs: HTMLElement[]
): HTMLElement {
  const box = h("details", { class: "parts", attrs: { open: "" } }, h("summary", { text: ui.tr(title) }));
  const runBtn = h("button", { class: "btn", text: ui.tr("toolRun"), attrs: { type: "button" } });
  const cancelBtn = h("button", { class: "btn", text: ui.tr("toolCancel"), attrs: { type: "button", hidden: "" } });
  const bar = h("progress", { attrs: { max: "100", value: "0", hidden: "" } }) as HTMLProgressElement;
  const label = h("span", { class: "muted" });
  const report = h("div", { class: "doctor-report" });
  const busy = (): void => {
    runBtn.disabled = true;
    cancelBtn.removeAttribute("hidden");
    bar.removeAttribute("hidden");
    report.replaceChildren();
  };
  const done = (lines: string[], cancelled: boolean, error: string | null): void => {
    runBtn.disabled = false;
    cancelBtn.setAttribute("hidden", "");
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
  void ui.onProgress((p) => {
    bar.max = p.total;
    bar.value = p.done;
    label.textContent = `${p.done}/${p.total} ${p.note}`;
  });
  box.append(h("div", { class: "tool-row" }, ...inputs, runBtn, cancelBtn), h("div", { class: "tool-row" }, bar, label), report);
  return box;
}

/** The two wired tools of the workbench: unpack a .pak and verify the archive CRCs. */
export function wiredTools(api: Api | null, tr: (key: Key) => string, onProgress: ToolsUi["onProgress"]): HTMLElement[] {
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
    async (api2) => api2.toolRoundtrip(rtPath.value.trim()),
    rtPath,
  );
  return [unpack, verify, pack, roundtrip];
}
