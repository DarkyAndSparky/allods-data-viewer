import { showNotice } from "./notice";
import { h } from "./dom";
import pkg from "../package.json";
import { copyText } from "./shortcuts";
import type { Ui } from "./ctx";

/** One error the window showed. */
export interface LoggedError {
  at: string;
  code: string;
  detail: string;
}

const MAX_LOG = 100;
const log: LoggedError[] = [];

/** Remembers an error that was shown to the person (the newest 100 are kept). */
export function logError(e: { code: string; detail: string }): void {
  log.push({ at: new Date().toISOString(), code: e.code, detail: e.detail });
  if (log.length > MAX_LOG) log.shift();
}

export function loggedErrors(): readonly LoggedError[] {
  return log;
}

export function clearErrorLog(): void {
  log.length = 0;
}

/** The text a person pastes into a bug report. */
export function errorReport(version: string): string {
  const head = `Allods Data Viewer ${version}\n${navigator.userAgent}\n`;
  return head + log.map((e) => `${e.at}  ${e.code}  ${e.detail}`).join("\n");
}

/** The error log of the Tools tab: the errors of this run with Copy and Clear. */
export function errorLogPanel(ui: Ui): HTMLElement {
  const list = h("div", { class: "doctor-report" });
  const title = h("span", { text: ui.tr("errLogTitle") });
  const redraw = (): void => {
    title.textContent = `${ui.tr("errLogTitle")} (${log.length})`;
    list.replaceChildren(
      ...(log.length === 0
        ? [h("p", { class: "muted", text: ui.tr("errLogEmpty") })]
        : log.map((e) => h("div", { class: "tool-row" }, h("span", { class: "chip", text: e.code }), h("span", { class: "muted", text: e.at.slice(11, 19) }), h("code", { text: e.detail })))),
    );
  };
  const copy = h("button", { class: "btn", text: ui.tr("errLogCopy"), attrs: { type: "button" } });
  copy.addEventListener("click", () => {
    void copyText(errorReport(pkg.version)).then((ok) => {
      showNotice(ui.notice, ui.tr(ok ? "copied" : "copyFailed"), ui.tr("close"));
    });
  });
  const clear = h("button", { class: "btn", text: ui.tr("errLogClear"), attrs: { type: "button" } });
  clear.addEventListener("click", () => {
    clearErrorLog();
    redraw();
  });
  const box = h(
    "details",
    { class: "parts" },
    h("summary", {}, title),
    h("div", { class: "tool-row" }, copy, clear),
    list,
  );
  redraw();
  box.addEventListener("toggle", redraw);
  return box;
}
