import { parseMesh } from "../mesh";
import { ModelViewer } from "../viewer";
import { toAppError } from "../api";
import { h } from "../dom";
import { formatBytes } from "../format";
import { tf } from "../i18n";
import { baseName } from "../paths";
import type { Preview } from "../api";
import { saveButton } from "../saveas";
import { crumbs } from "../folder";
import { locViewer } from "./loc";
import { imagePane } from "./image";
import { audioPane } from "./audio";
import { videoPane } from "./video";
import { scenePanel } from "./scene";
import { clipPicker, partsPanel, siblingTextures, type ModelUi } from "./model";
import { KIND_KEYS } from "../search";
import type { Ui } from "../ctx";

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
  ui.closeViewer();
  ui.revoke();
  ui.view.replaceChildren(h("p", { class: "muted", text: ui.tr("loading") }));
  try {
    const p = await ui.api.preview(path, textureIndex);
    if (seq !== ui.previewSeq) return;
    const actions = h("div", { class: "toolbar" }, saveButton(ui, "saveRaw", "filterAll", "*", "raw", path));
    if (p.kind === "image") {
      actions.append(saveButton(ui, "savePng", "filterPng", "png", "png", path, { textureIndex: p.index }));
    }
    if (p.kind === "text" || p.kind === "loc") {
      actions.append(
        saveButton(ui, "saveTxt", "filterTxt", "txt", "txt", path),
        saveButton(ui, "saveHtml", "filterHtml", "html", "html", path),
        saveButton(ui, "saveXml", "filterXml", "xml", "xml", path),
      );
    }
    if (p.kind === "model") {
      actions.append(
        saveButton(ui, "saveGlb", "filterGlb", "glb", "glb", path),
        saveButton(ui, "saveObj", "filterObj", "obj", "obj", path),
      );
    }
    actions.classList.add("actions");
    const body = await previewBody(ui, path, p, focusId);
    if (seq !== ui.previewSeq) return;
    // The info panel to the right: the file name, its kind and the export buttons.
    const kindKey = KIND_KEYS[previewKind(p.kind)];
    const info = h(
      "aside",
      { class: "infopanel" },
      h("h2", { class: "file-title", text: baseName(path) }),
      h("p", { class: "muted", text: kindKey ? ui.tr(kindKey) : "" }),
      h("div", { class: "info-actions" }, actions),
    );
    ui.view.replaceChildren(
      crumbs(ui, path, false),
      h("div", { class: "view-split" }, h("div", { class: "view-body" }, body), info),
    );
  } catch (e) {
    if (seq === ui.previewSeq) {
      ui.view.replaceChildren();
      ui.showError(toAppError(e));
    }
  }
}

/** The pane for one kind of file. */
async function previewBody(ui: Ui, path: string, p: Preview, focusId?: number): Promise<HTMLElement> {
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
      const box = h("div", {}, h("pre", { class: "text", text: p.text }));
      if (p.truncated) box.prepend(h("p", { class: "muted", text: ui.tr("textTruncated") }));
      return box;
    }
    case "binary":
      return h(
        "div",
        {},
        h("p", { class: "muted", text: tf(ui.lang, "binaryInfo", { size: formatBytes(p.len, ui.lang) }) }),
        h("pre", { class: "text", text: p.hex }),
      );
    case "image":
      return imagePane(ui, path, p);
    case "model":
      return modelPane(ui, path, p);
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
  const original = h("pre", { class: "text", text: source });
  const show = (picture: boolean): void => {
    img.hidden = !picture;
    original.hidden = picture;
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
  return h("div", {}, h("div", { class: "toolbar" }, pictureBtn, sourceBtn), cleaned, note, img, original);
}

/** The 3D pane: the stage, the viewer switches, and the texture/clip controls. */
async function modelPane(ui: Ui, path: string, p: Extract<Preview, { kind: "model" }>): Promise<HTMLElement> {
  const api = ui.api;
  const box = h("div", { class: "model" });
  box.append(
    h("p", { text: tf(ui.lang, "modelInfo", {
        vertices: tf(ui.lang, "vertexCount", { count: p.vertices }),
        triangles: tf(ui.lang, "triangleCount", { count: p.triangles }),
      }) }),
    h("details", { class: "note" }, h("summary", { text: ui.tr("modelNoteTitle") }), h("p", { class: "muted", text: ui.tr("modelNote") })),
  );
  if (!api) return box;
  const stage = h("div", { class: "stage" });
  const bar = h("div", { class: "toolbar" });
  const wire = h("input", { attrs: { type: "checkbox", id: "wire" } });
  const zup = h("input", { attrs: { type: "checkbox", id: "zup" } });
  const reset = h("button", { class: "btn", text: ui.tr("resetView"), attrs: { type: "button" } });
  const resetAll = h("button", { class: "btn", text: ui.tr("resetAll"), attrs: { type: "button", title: ui.tr("resetAllTip") } });
  bar.append(
    h("label", {}, wire, ui.tr("wireframe")),
    h("label", {}, zup, ui.tr("zUp")),
    reset,
    resetAll,
  );
  // The settings sit under the model, so the picture stays where the eye is.
  box.append(stage, bar);
  try {
    const viewer = new ModelViewer(stage, parseMesh(await api.mesh(path)));
    ui.viewer = viewer;
    wire.addEventListener("change", () => viewer.setWireframe(wire.checked));
    zup.addEventListener("change", () => viewer.setZUp(zup.checked));
    reset.addEventListener("click", () => viewer.resetView());
    const scene = scenePanel((k) => ui.tr(k), viewer);
    box.append(scene.el);
    const picker = clipPicker(modelUi(ui), path, viewer, bar);
    resetAll.addEventListener("click", () => {
      wire.checked = false;
      zup.checked = false;
      viewer.setWireframe(false);
      viewer.setZUp(false);
      viewer.resetView();
      scene.reset();
      void picker.then((c) => c?.reset());
    });
  } catch (e) {
    stage.replaceChildren(h("p", { class: "muted", text: ui.tr("webglMissing") }));
    console.error(e);
  }
  return box;
}
