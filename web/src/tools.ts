import { clientDiffPanel } from "./clientdiff";
import { withBrowse } from "./pathpick";
import { doctorHint, statusHelp } from "./doctor-hints";
import { errorLogPanel } from "./errlog";
import { toAppError } from "./api";
import { wiredTools } from "./tools-jobs";
import { h } from "./dom";
import { tf, type Key } from "./i18n";
import { save, saved } from "./state";
import type { Ui } from "./ctx";

/**
 * The scaffold of the future tools tab (repacker, converters, editors). No operation is wired
 * yet; each entry lists the CLI command it will wrap (roadmap track G).
 */
export function toolsPane(ui: Ui): HTMLElement {
  const doctor = doctorPanel(ui);
  const jobs = wiredTools(ui.api, (key) => ui.tr(key), (toolId, handler) => ui.api?.onToolProgress(toolId, handler) ?? Promise.resolve(), ui.dialogs);
  const entries: [Key, string][] = [
    ["toolUnpack", "adv extract / extract-all"],
    ["toolRepack", "adv pack (R-2, R-5)"],
    ["toolRoundtrip", "adv verify-roundtrip (R-3)"],
    ["toolVerify", "adv verify"],
    ["toolTex", "adv tex convert"],
    ["toolAudio", "adv audio export / audio scan"],
    ["toolGeom", "adv geom glb / obj"],
    ["toolLoc", "adv loc dump; writer in R-6"],
    ["toolDb", "adv db (F-1)"],
    ["toolGameVer", "game.version editor"],
    ["toolDoctor", "adv doctor (D-3)"],
  ];
  // Everything already wired above (the doctor panel and the four job panels) is dropped from
  // the scaffold list, or it would show twice: a working panel and a disabled look-alike button
  // underneath it that does nothing when clicked.
  const wired = new Set<Key>(["toolDoctor", "toolUnpack", "toolRepack", "toolRoundtrip", "toolVerify"]);
  const rows = entries
    .filter(([key]) => !wired.has(key))
    .map(([key, cmd]) =>
      h(
        "div",
        { class: "tool-row tool-planned" },
        h("span", { text: ui.tr(key) }),
        h("code", { class: "muted", text: cmd }),
        h("span", { class: "chip", text: ui.tr("toolPlannedChip") }),
      ),
    );
  const section = (key: Key, ...kids: HTMLElement[]) =>
    h("div", { class: "tools-section" }, h("h3", { class: "tools-section-title", text: ui.tr(key) }), ...kids);
  return h(
    "section",
    { class: "tools" },
    h("h2", { text: ui.tr("toolsTitle") }),
    h("p", { class: "muted", text: ui.tr("toolsNote") }),
    section("toolsSectionArchive", jobs.unpack, jobs.verify, jobs.pack, jobs.roundtrip, clientDiffPanel(ui)),
    section("toolsSectionConvert", jobs.texImport),
    section("toolsSectionDiagnostics", doctor, errorLogPanel(ui), jobs.console),
    section("toolsSectionPlanned", h("p", { class: "muted", text: ui.tr("toolsPlannedNote") }), ...rows),
  );
}

/** The diagnostics tool: the first tool that is wired, through the same checks as `adv doctor`. */
function doctorPanel(ui: Ui): HTMLElement {
  const input = h("input", {
    class: "path",
    attrs: { type: "text", placeholder: ui.tr("toolDoctorPath"), "aria-label": ui.tr("toolDoctorPath"), spellcheck: "false" },
  });
  input.value = saved("path") ?? "";
  const manifest = h("input", {
    class: "path",
    attrs: { type: "text", placeholder: ui.tr("toolDoctorManifest"), "aria-label": ui.tr("toolDoctorManifest"), spellcheck: "false" },
  });
  const run = h("button", { class: "btn", text: ui.tr("toolDoctorRun"), attrs: { type: "button" } });
  run.disabled = !ui.api;
  const report = h("div", { class: "doctor-report" });
  run.addEventListener("click", () => {
    if (!ui.api) return;
    save("path", input.value);
    report.replaceChildren(h("p", { class: "muted", text: ui.tr("loading") }));
    ui.api
      .doctor(input.value.trim(), manifest.value)
      .then((checks) => {
        report.replaceChildren(
          ...checks.map((c) =>
            h(
              "div",
              { class: `tool-row doctor-${c.status}` },
              h("span", { class: `chip${c.status === "fail" ? " active" : ""}`, text: c.status, attrs: statusHelp(c.status) ? { title: ui.tr(statusHelp(c.status)!) } : {} }),
              h("span", {}, h("strong", { text: c.check }), " — ", c.message,
                ...(doctorHint(c.check, c.status) ? [h("br"), h("span", { class: "muted", text: ui.tr(doctorHint(c.check, c.status)!) })] : [])),
            ),
          ),
        );
      })
      .catch((e) => {
        report.replaceChildren(h("p", { class: "muted", text: String(toAppError(e).detail) }));
      });
  });
  return h(
    "details",
    { class: "parts", attrs: { open: "" } },
    h("summary", {}, h("span", { text: ui.tr("toolDoctor") }), h("span", { class: "tool-badge safe", text: ui.tr("toolBadgeSafe") })),
    h("div", { class: "tool-row" }, withBrowse(input, "either", ui.dialogs, (k) => ui.tr(k)), run),
    h("div", { class: "tool-row" }, manifest),
    report,
  );
}
