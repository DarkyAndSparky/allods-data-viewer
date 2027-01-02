import type { Dialogs } from "./dialogs";
import { withBrowse, type PickMode } from "./pathpick";
import { toAppError, type Api } from "./api";
const NL = String.fromCharCode(10);
import { h } from "./dom";
import type { Key } from "./i18n";
import { consolePanel } from "./console";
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
  let operationSeq = 0;
  pauseBtn.addEventListener("click", () => {
    if (!ui.api || pauseBtn.disabled) return;
    const request = operationSeq;
    const action = paused ? ui.api.toolResume() : ui.api.toolPause();
    pauseBtn.disabled = true;
    void action
      .then((ok) => {
        if (!ok || request !== operationSeq) return;
        paused = !paused;
        pauseBtn.textContent = ui.tr(paused ? "toolResume" : "toolPause");
      })
      .catch((error: unknown) => {
        if (request === operationSeq) report.replaceChildren(h("p", { class: "muted", text: String(toAppError(error).detail) }));
      })
      .finally(() => {
        if (request === operationSeq) pauseBtn.disabled = false;
      });
  });
  const bar = h("progress", { attrs: { max: "100", value: "0", hidden: "" } }) as HTMLProgressElement;
  const label = h("span", { class: "muted" });
  const report = h("div", { class: "doctor-report" });
  const busy = (): void => {
    operationSeq++;
    runBtn.disabled = true;
    cancelBtn.removeAttribute("hidden");
    pauseBtn.removeAttribute("hidden");
    bar.removeAttribute("hidden");
    report.replaceChildren();
  };
  const done = (lines: string[], cancelled: boolean, error: string | null): void => {
    operationSeq++;
    pauseBtn.disabled = false;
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

/** The wired tools of the workbench, grouped the way `toolsPane` lays them out. */
export interface WiredTools {
  unpack: HTMLElement;
  verify: HTMLElement;
  pack: HTMLElement;
  roundtrip: HTMLElement;
  texImport: HTMLElement;
  console: HTMLElement;
}

/** The wired tools of the workbench: unpack, verify CRCs, pack, round trip and the console. */
export function wiredTools(api: Api | null, tr: (key: Key) => string, onProgress: ToolsUi["onProgress"], dialogs: Dialogs | null = null): WiredTools {
  const ui: ToolsUi = { api, tr, onProgress };
  const pick = (input: HTMLInputElement, mode: PickMode): HTMLElement => withBrowse(input, mode, dialogs, tr);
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
    pick(pakPath, "pak"),
    pick(outPath, "folder"),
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
    pick(verifyPath, "either"),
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
  packFolder.value = saved("tool.packFolder") ?? "";
  packSource.value = saved("tool.packSource") ?? "";
  packOutput.value = saved("tool.packOutput") ?? "";
  const pack = jobPanel(
    ui,
    "toolRepack",
    "pack",
    true,
    async (api2) => {
      save("tool.packFolder", packFolder.value);
      save("tool.packSource", packSource.value);
      save("tool.packOutput", packOutput.value);
      return api2.toolPack(packFolder.value.trim(), packSource.value.trim(), packOutput.value.trim());
    },
    pick(packFolder, "folder"),
    pick(packSource, "pak"),
    pick(packOutput, "newpak"),
  );
  const rtPath = h("input", {
    class: "path",
    attrs: { type: "text", placeholder: tr("toolRoundtripPath"), "aria-label": tr("toolRoundtripPath"), spellcheck: "false" },
  });
  rtPath.value = saved("tool.roundtrip") ?? "";
  const roundtrip = jobPanel(
    ui,
    "toolRoundtrip",
    "roundtrip",
    false,
    async (api2) => {
      save("tool.roundtrip", rtPath.value);
      return api2.toolRoundtrip(rtPath.value.trim());
    },
    pick(rtPath, "pak"),
  );
  const box = (key: Key, name: string): HTMLInputElement => {
    const input = h("input", { class: "path", attrs: { type: "text", placeholder: tr(key), "aria-label": tr(key), spellcheck: "false" } });
    input.value = saved(name) ?? "";
    return input;
  };
  const texImage = box("toolTexImage", "tool.texImage");
  const texLike = box("toolTexLike", "tool.texLike");
  const texOut = box("toolTexOutput", "tool.texOut");
  const texDxt = h("select", { attrs: { "aria-label": tr("toolTexFormat") } },
    h("option", { text: tr("toolTexFormatAuto"), attrs: { value: "" } }),
    ...[1, 3, 5].map((n) => h("option", { text: `DXT${n}`, attrs: { value: String(n) } })),
  ) as HTMLSelectElement;
  const texImport = jobPanel(
    ui,
    "toolTexImport",
    "tex-import",
    true,
    async (api2) => {
      save("tool.texImage", texImage.value);
      save("tool.texLike", texLike.value);
      save("tool.texOut", texOut.value);
      return api2.toolTexImport(texImage.value.trim(), texLike.value.trim(), texDxt.value ? Number(texDxt.value) : null, texOut.value.trim());
    },
    pick(texImage, "image"),
    pick(texLike, "bin"),
    pick(texOut, "newbin"),
    texDxt,
  );
  const console = consolePanel(api, tr);
  return { unpack, verify, pack, roundtrip, texImport, console };
}
