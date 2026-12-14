import { h } from "./dom";
import type { Key } from "./i18n";
import type { Ui } from "./ctx";

/**
 * The scaffold of the future tools tab (repacker, converters, editors). No operation is wired
 * yet; each entry lists the CLI command it will wrap (roadmap track G).
 */
export function toolsPane(ui: Ui): HTMLElement {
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
  const rows = entries.map(([key, cmd]) =>
    h(
      "div",
      { class: "tool-row" },
      h("button", { class: "btn", text: ui.tr(key), attrs: { type: "button", disabled: "" } }),
      h("code", { class: "muted", text: cmd }),
    ),
  );
  return h(
    "section",
    { class: "tools" },
    h("h2", { text: ui.tr("toolsTitle") }),
    h("p", { class: "muted", text: ui.tr("toolsNote") }),
    ...rows,
  );
}
