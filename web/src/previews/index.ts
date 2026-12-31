import { accordion, infoForm, infoSections } from "../infosections";
import { parseMesh } from "../mesh";
import { ModelViewer, VIEW_SIDES, type ViewSide } from "../viewer";
import { toAppError } from "../api";
import { h } from "../dom";
import { formatBytes } from "../format";
import { tf } from "../i18n";
import { baseName } from "../paths";
import type { Preview } from "../api";
import { saveButton, workCopyButton } from "../saveas";
import { withExtension } from "../dialogs";
import { crumbs } from "../folder";
import { iconBtn, setPanelKind, setPanels, panelState } from "../layout";
import { save, saved } from "../state";
import { copyPng } from "../snapshot-copy";
import { showErrorNotice, showNotice } from "../notice";
import { locViewer } from "./loc";
import { imagePane } from "./image";
import { wirePanZoom } from "./panzoom";
import { audioPane } from "./audio";
import { videoPane } from "./video";
import { mediaPane, mediaType } from "./media";
import { officeType, officePane } from "./office";
import { pdfType, pdfPane, disposePdfViewer } from "./pdf";
import { mountHexViewer } from "./hex";
import { textBlock } from "./textfind";
import { scenePanel } from "./scene";
import { clipPicker, partsPanel, siblingTextures, type ModelUi } from "./model";
import { KIND_KEYS } from "../search";
import { previewFacts } from "../infofacts";
import type { Ui } from "../ctx";
import { inWorkDir } from "../workdir";

/** The preview kind in the terms of the census kinds, for the info panel label. */
function previewKind(kind: string): string {
  return kind === "image" ? "texture" : kind === "loc" || kind === "bev" || kind === "svg" ? "text" : kind;
}

/** The model controls (clip picker, parts panel) bound to the application state. */
function modelUi(ui: Ui): ModelUi {
  return {
    api: ui.api,
    lang: ui.lang,
    isCurrent: (v) => ui.viewer === v,
    tr: (key) => ui.tr(key),
    reportError: (message) => showErrorNotice(ui.notice, message, ui.tr("close")),
    siblingTextures: (mp) => siblingTextures(ui.api, mp),
    partsPanel: (mp, changed) => partsPanel(modelUi(ui), mp, changed),
  };
}

/**
 * Shows a file in the main area: crumbs, the title, the pane for its kind and the actions.
 * `textureIndex` re-reads a texture with another candidate size; `focusId` scrolls a `.loc`.
 */
export async function selectPreview(ui: Ui, path: string, textureIndex?: number, focusId?: number): Promise<void> {
  if (!ui.api) return;
  ui.folderView = null;
  ui.selected = path;
  const seq = ++ui.previewSeq;
  ui.clearError();
  ui.stopAudio();
  disposePdfViewer();
  ui.view.querySelectorAll<HTMLMediaElement>("audio.native-media-player, video.native-media-player").forEach((player) => {
    player.pause();
    player.removeAttribute("src");
    player.load();
  });
  ui.closeViewer();
  ui.revoke();
  ui.view.replaceChildren(h("p", { class: "muted", text: ui.tr("loading") }));
  try {
    const p = await ui.api.preview(path, textureIndex);
    if (seq !== ui.previewSeq) return;
    setPanelKind(previewKind(p.kind));
    save("adv.place", JSON.stringify({ file: path }));
    const actions = h("div", { class: "toolbar" }, saveButton(ui, "saveRaw", "filterAll", "*", "raw", path));
    actions.append(workCopyButton(ui, path));
    if (p.kind === "image") {
      actions.append(saveButton(ui, "savePng", "filterPng", "png", "png", path, { textureIndex: p.index }));
    }
    if (p.kind === "text" || p.kind === "loc") {
      actions.append(
        saveButton(ui, "saveTxt", "filterTxt", "txt", "txt", path),
        saveButton(ui, "saveHtml", "filterHtml", "html", "html", path),
        saveButton(ui, "saveXml", "filterXml", "xml", "xml", path),
      );
      if (/\.loc$/i.test(path)) actions.append(saveButton(ui, "saveCsv", "filterCsv", "csv", "csv", path));
    }
    if (p.kind === "video") actions.append(saveButton(ui, "saveAvi", "filterAvi", "avi", "avi", path));
    if (p.kind === "model") {
      actions.append(
        saveButton(ui, "saveGlb", "filterGlb", "glb", "glb", path),
        saveButton(ui, "saveObj", "filterObj", "obj", "obj", path),
      );
    }
    actions.classList.add("actions");
    let body = await previewBody(ui, path, p, focusId, () => seq === ui.previewSeq);
    if (seq !== ui.previewSeq) return;
    // The snapshot buttons of the 3D pane sit with the save buttons.
    for (const b of Array.from(body.querySelectorAll(".snap-move"))) actions.append(b);
    // The info panel to the right: the file name, its kind and the export buttons.
    const kindKey = KIND_KEYS[previewKind(p.kind)];
    const sections = infoSections(path, kindKey ? ui.tr(kindKey) : "", previewFacts(p));
    const info = h(
      "aside",
      { class: "infopanel" },
      h("h2", { class: "file-title", text: baseName(path) }),
      h("p", { class: "muted", text: kindKey ? ui.tr(kindKey) : "" }),
      accordion(ui, sections),
    );
    const handle = iconBtn("\u203A", ui.tr("infoHide"), "info");
    handle.classList.add("info-handle");
    handle.addEventListener("click", () => setPanels(ui.host, (k) => ui.tr(k), { info: !panelState().info }));

    // HEX is a preview mode, not a disclosure panel. It gets the same central workspace as
    // image/model/video previews while keeping the file and export information beside it.
    const hexModeButton = h("button", {
      class: "btn preview-hex-toggle",
      text: "HEX",
      attrs: {
        type: "button",
        "aria-label": ui.tr("hexTitle"),
        "aria-pressed": "false",
        title: ui.tr("hexOpenViewer"),
      },
    });
    const previewModeButton = h("button", {
      class: "btn preview-plain-toggle active",
      text: ui.tr("hexModePreview"),
      attrs: { type: "button", "aria-pressed": "true", title: ui.tr("hexBackToPreview") },
    });
    const infoModeButton = h("button", {
      class: "btn preview-info-toggle",
      text: ui.tr("infoTab"),
      attrs: { type: "button", "aria-pressed": "false", title: ui.tr("infoTabTip") },
    });
    const modeBar = h("div", { class: "preview-modebar", attrs: { role: "group" } }, previewModeButton, hexModeButton, infoModeButton);
    const content = h("div", { class: "preview-content" }, body);
    // The "Information" tab sits over the preview: the preview below keeps its state.
    const infoHost = h("div", { class: "preview-info", attrs: { hidden: "" } }, infoForm(ui, sections));
    infoHost.hidden = true;
    const setInfo = (on: boolean): void => {
      infoHost.hidden = !on;
      content.hidden = on;
      infoModeButton.classList.toggle("active", on);
      infoModeButton.setAttribute("aria-pressed", String(on));
      if (on) {
        previewModeButton.classList.remove("active");
        hexModeButton.classList.remove("active");
      } else {
        updateHexButton();
      }
    };
    infoModeButton.addEventListener("click", () => setInfo(Boolean(infoHost.hidden)));
    const viewBody = h("div", { class: "view-body preview-workspace" }, modeBar, h("div", { class: "preview-actions" }, actions), content, infoHost);

    let hexHost: HTMLElement | null = null;
    let hexActive = false;
    let modeRequest = 0;

    const updateHexButton = (): void => {
      hexModeButton.classList.toggle("active", hexActive);
      hexModeButton.setAttribute("aria-pressed", String(hexActive));
      hexModeButton.title = ui.tr(hexActive ? "hexBackToPreview" : "hexOpenViewer");
      previewModeButton.classList.toggle("active", !hexActive);
      previewModeButton.setAttribute("aria-pressed", String(!hexActive));
    };

    const setHexMode = async (active: boolean): Promise<void> => {
      if (!infoHost.hidden) setInfo(false);
      const request = ++modeRequest;
      hexActive = active;
      updateHexButton();

      if (active) {
        // Stop native media playback while the HEX workspace is visible.
        content.querySelectorAll<HTMLMediaElement>("audio.native-media-player, video.native-media-player").forEach((player) => player.pause());
        // Stop GPU/video work while its preview is hidden. It is recreated when returning.
        if (p.kind === "model") ui.closeViewer();
        if (p.kind === "video") {
          ui.player?.dispose();
          ui.player = null;
        }
        if (!hexHost) {
          const host = h("div", { class: "fill adv-hex-workspace" });
          try {
            if (!ui.api) throw new Error("backend is not available");
            const dialogs = ui.dialogs;
            mountHexViewer(host, path, ui.api, (key) => ui.tr(key), { saveTo: dialogs ? (name) => dialogs.saveTo(inWorkDir(name), []) : undefined });
          } catch (error) {
            // Never leave the pane silently unchanged: show why the workspace could not start.
            host.replaceChildren(h("div", { class: "hx-error", attrs: { role: "alert" } }, `${ui.tr("hexReadFailed")}: ${toAppError(error).detail}`));
          }
          hexHost = host;
        }
        content.replaceChildren(hexHost);
        return;
      }

      // ModelViewer owns a WebGL renderer and video previews own a decoder/player. Rebuild these
      // resource-backed panes instead of keeping their render/decode loops alive off-screen.
      if (p.kind === "model" || p.kind === "video") {
        ui.closeViewer();
        if (p.kind === "video") {
          ui.player?.dispose();
          ui.player = null;
        }
        try {
          const restored = await previewBody(
            ui,
            path,
            p,
            focusId,
            () => seq === ui.previewSeq && request === modeRequest && !hexActive,
          );
          if (seq !== ui.previewSeq) return;
          if (request !== modeRequest || hexActive) {
            if (p.kind === "model") ui.closeViewer();
            if (p.kind === "video") {
              ui.player?.dispose();
              ui.player = null;
            }
            return;
          }
          body = restored;
        } catch (error) {
          if (seq === ui.previewSeq && request === modeRequest) {
            // The HEX workspace is still visible; keep the toggle state in sync with it.
            hexActive = true;
            updateHexButton();
            const appError = toAppError(error);
            ui.showError(appError);
            showErrorNotice(ui.notice, appError.detail, ui.tr("close"));
          }
          return;
        }
      }
      if (seq === ui.previewSeq && request === modeRequest) content.replaceChildren(body);
    };

    hexModeButton.addEventListener("click", () => void setHexMode(!hexActive));
    previewModeButton.addEventListener("click", () => void (!infoHost.hidden ? setInfo(false) : hexActive && setHexMode(false)));
    ui.view.replaceChildren(
      crumbs(ui, path, false),
      h("div", { class: "view-split" }, viewBody, info, handle),
    );
    // Preview is always the default view; HEX opens only on request.
  } catch (e) {
    if (seq === ui.previewSeq) {
      ui.view.replaceChildren();
      const appError = toAppError(e);
      ui.showError(appError);
      showErrorNotice(ui.notice, appError.detail, ui.tr("close"));
    }
  }
}

/** The pane for one kind of file. */
export async function previewBody(
  ui: Ui,
  path: string,
  p: Preview,
  focusId?: number,
  isCurrent: () => boolean = () => true,
): Promise<HTMLElement> {
  const api = ui.api;
  switch (p.kind) {
    case "loc":
      return locViewer(ui, path, p.count, p.keys, focusId);
    case "bev": {
      const hex = `0x${p.version.toString(16).toUpperCase().padStart(8, "0")}`;
      const list = (title: string, items: string[]): HTMLElement[] => [
        h("h3", { text: `${title} (${items.length})` }),
        h("pre", { class: "text", text: items.join("\n") }),
      ];
      return h(
        "div",
        {},
        h("h3", { text: ui.tr("bevTitle") }),
        h("p", { text: `${ui.tr("bevProject")}: ${p.project}` }),
        h("p", { text: `${ui.tr("bevVersion")}: ${hex}` }),
        ...(p.languages.length > 0 ? [h("p", { text: `${ui.tr("bevLanguages")}: ${p.languages.join(", ")}` })] : []),
        ...list(ui.tr("bevChunks"), p.chunks.map(([tag, size]) => `${tag}  ${size}`)),
        ...(p.banks.length > 0 ? list(ui.tr("bevBanks"), p.banks) : []),
        ...(p.categories.length > 0 ? list(ui.tr("bevCategories"), p.categories) : []),
        ...list(ui.tr("bevNames"), p.names),
        ...list(ui.tr("bevPaths"), p.paths),
        ...(p.waves.length > 0 ? list(ui.tr("bevWaves"), p.waves) : []),
        ...(p.events.length > 0 ? list(ui.tr("bevEvents"), p.events) : []),
        ...(p.sounds.length > 0
          ? [
              h("h3", { text: `${ui.tr("bevSounds")} (${p.sounds.filter((l) => !l.startsWith(" ")).length})` }),
              h("pre", { class: "text", text: p.sounds.join("\n") }),
            ]
          : []),
      );
    }
    case "svg":
      return svgView(ui, path, p.svg, p.source, p.removed, p.removed_names);
    case "text": {
      const box = h("div", {}, textBlock((k) => ui.tr(k), p.text));
      if (p.truncated) box.prepend(h("p", { class: "muted", text: ui.tr("textTruncated") }));
      return box;
    }
    case "binary": {
      if (pdfType(path)) return pdfPane(ui, path);
      const media = mediaType(path);
      if (media) return mediaPane(ui, path, media);
      const office = officeType(path);
      if (office) return officePane(ui, path, office);
      return h("p", { class: "muted", text: tf(ui.lang, "binaryInfo", { size: formatBytes(p.len, ui.lang) }) });
    }
    case "image":
      return imagePane(ui, path, p);
    case "model":
      return modelPane(ui, path, p, isCurrent);
    case "animation":
      return h(
        "div",
        {},
        h("p", {
          text: tf(ui.lang, "animInfo", {
            frames: tf(ui.lang, "frameCount", { count: p.frames }),
            fps: p.fps,
            seconds: p.seconds.toFixed(2),
            bones: tf(ui.lang, "boneCount", { count: p.bones }),
          }),
        }),
        h("p", { class: "muted", text: ui.tr("animNote") }),
      );
    case "video":
      return videoPane(ui, api, path, p);
    case "audio":
      return audioPane(ui, path, p.streams);
  }
}

/**
 * An SVG file. The core has already sanitised it (allow-list of elements and attributes); the page
 * draws that clean copy as an image, where scripts and outside links do not run either.
 * The original text is one click away.
 */
function svgView(ui: Ui, path: string, svg: string, source: string, removed: number, names: string[]): HTMLElement {
  const pictureBtn = h("button", { class: "btn", text: ui.tr("svgPicture"), attrs: { type: "button" } });
  const sourceBtn = h("button", { class: "btn", text: ui.tr("svgSource"), attrs: { type: "button" } });
  const note = h("p", { class: "muted" });
  const img = h("img", {
    class: "picture",
    attrs: { src: ui.blobUrl(new TextEncoder().encode(svg).buffer, "image/svg+xml"), alt: baseName(path) },
  });
  const original = textBlock((k) => ui.tr(k), source);
  // The picture sits in a zoomable frame (Ctrl + wheel, drag); 0 means "fit to the window".
  const wrap = h("div", { class: "picture-wrap svg-wrap" }, img);
  let zoom = 0;
  const applyZoom = (): void => {
    img.classList.toggle("fit", zoom === 0);
    img.style.width = zoom === 0 ? "" : `${((img.naturalWidth || 800) * zoom) / 100}px`;
  };
  wirePanZoom(wrap, img, () => zoom, (z) => {
    zoom = z;
    applyZoom();
  });
  applyZoom();
  const show = (picture: boolean): void => {
    wrap.hidden = !picture;
    original.hidden = picture;
    // Move the view to what was asked for: the picture, or the start of the source text.
    const target = picture ? wrap : original;
    target.scrollIntoView?.({ block: "nearest" });
  };
  img.addEventListener("error", () => {
    note.textContent = ui.tr("svgBroken");
    show(false);
  });
  pictureBtn.addEventListener("click", () => {
    note.textContent = "";
    show(true);
  });
  sourceBtn.addEventListener("click", () => show(false));
  show(true);
  const cleaned =
    removed > 0
      ? h("p", { class: "muted", text: tf(ui.lang, "svgCleaned", { n: removed, names: names.join(", ") }) })
      : h("p", { class: "muted", text: ui.tr("svgClean") });
  return h("div", {}, h("div", { class: "toolbar" }, pictureBtn, sourceBtn), cleaned, note, wrap, original);
}

/** The 3D pane: the stage, the viewer switches, and the texture/clip controls. */
async function modelPane(
  ui: Ui,
  path: string,
  p: Extract<Preview, { kind: "model" }>,
  isCurrent: () => boolean = () => true,
): Promise<HTMLElement> {
  const api = ui.api;
  const box = h("div", { class: "model fill" });
  const infoLine = h("span", { text: tf(ui.lang, "modelInfo", {
        vertices: tf(ui.lang, "vertexCount", { count: p.vertices }),
        triangles: tf(ui.lang, "triangleCount", { count: p.triangles }),
      }) });
  infoLine.title = ui.tr("modelNote");
  if (!api) return h("div", {}, h("p", {}, infoLine), h("p", { class: "muted", text: ui.tr("modelNote") }));
  const stage = h("div", { class: "stage" });
  const bar = h("div", { class: "toolbar" });
  const wire = h("input", { attrs: { type: "checkbox", id: "wire" } });
  const zup = h("input", { attrs: { type: "checkbox", id: "zup" } });
  const flat = h("input", { attrs: { type: "checkbox", id: "flat" } });
  const sides = h("select", { attrs: { "aria-label": ui.tr("viewFrom"), title: ui.tr("viewFrom") } }, h("option", { text: ui.tr("viewFrom"), attrs: { value: "" } }));
  for (const v of VIEW_SIDES) sides.append(h("option", { text: ui.tr(`view_${v}`), attrs: { value: v } }));
  const dimsLine = h("span", { class: "muted" });
  const reset = h("button", { class: "btn", text: ui.tr("resetView"), attrs: { type: "button" } });
  const resetAll = h("button", { class: "btn", text: ui.tr("resetAll"), attrs: { type: "button", title: ui.tr("resetAllTip") } });
  const shot = h("button", { class: "btn", text: ui.tr("screenshot"), attrs: { type: "button", title: ui.tr("screenshotTip") } });
  shot.disabled = !ui.dialogs;
  shot.classList.add("snap-move");
  const copyShot = h("button", { class: "btn snap-move", text: ui.tr("copyShot"), attrs: { type: "button", title: ui.tr("copyShotTip") } });
  bar.append(
    h("label", {}, wire, ui.tr("wireframe")),
    h("label", {}, zup, ui.tr("zUp")),
    h("label", {}, flat, ui.tr("flatShading")),
    sides,
    reset,
    resetAll,
    shot,
    copyShot,
    infoLine,
    dimsLine,
  );
  // The settings sit under the model, so the picture stays where the eye is.
  box.append(stage, bar);
  try {
    const meshData = await api.mesh(path);
    if (!isCurrent()) return box;
    const viewer = new ModelViewer(stage, parseMesh(meshData));
    ui.viewer = viewer;
    wire.addEventListener("change", () => viewer.setWireframe(wire.checked));
    flat.addEventListener("change", () => viewer.setFlat(flat.checked));
    sides.addEventListener("change", () => {
      if (sides.value !== "") {
        viewer.viewFrom(sides.value as ViewSide);
        save("adv.viewSide", sides.value);
      }
      sides.value = "";
    });
    const side = saved("adv.viewSide");
    if (side !== null && (VIEW_SIDES as readonly string[]).includes(side)) viewer.viewFrom(side as ViewSide);
    const [dx, dy, dz] = viewer.size().map((n) => Math.round(n * 100) / 100);
    dimsLine.textContent = tf(ui.lang, "modelSize", { x: dx ?? 0, y: dy ?? 0, z: dz ?? 0 });
    zup.addEventListener("change", () => viewer.setZUp(zup.checked));
    reset.addEventListener("click", () => viewer.resetView());
    shot.addEventListener("click", async () => {
      if (!ui.dialogs) return;
      const dest = await ui.dialogs.saveTo(withExtension(baseName(path), "png"), [{ name: ui.tr("filterPng"), extensions: ["png"] }]);
      if (!dest) return;
      ui.clearError();
      try {
        await api.saveScreenshot(dest, await viewer.snapshotPng());
        showNotice(ui.notice, tf(ui.lang, "saved", { path: dest }), ui.tr("close"));
      } catch (e) {
        ui.showError(toAppError(e));
      }
    });
    copyShot.addEventListener("click", async () => {
      const ok = await copyPng(await viewer.snapshotPng());
      showNotice(ui.notice, ui.tr(ok ? "copied" : "copyFailed"), ui.tr("close"));
    });
    const scene = scenePanel((k) => ui.tr(k), viewer);
    box.append(scene.el);
    const picker = clipPicker(modelUi(ui), path, viewer, bar);
    resetAll.addEventListener("click", () => {
      wire.checked = false;
      flat.checked = false;
      viewer.setFlat(false);
      zup.checked = false;
      viewer.setWireframe(false);
      viewer.setZUp(false);
      viewer.resetView();
      scene.reset();
      void picker.then((c) => c?.reset());
    });
  } catch (e) {
    const detail = toAppError(e).detail;
    stage.replaceChildren(h("div", { class: "viewer-stage-error", attrs: { role: "alert" } },
      h("span", { class: "viewer-stage-error-icon", text: "⚠", attrs: { "aria-hidden": "true" } }),
      h("strong", { text: ui.tr("previewFailed") }),
      h("code", { text: detail }),
    ));
    showErrorNotice(ui.notice, detail, ui.tr("close"));
    console.error(e);
  }
  return box;
}
