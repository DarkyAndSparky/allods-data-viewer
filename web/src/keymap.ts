import type { Key } from "./i18n";
import { save, saved } from "./state";

/** The actions whose keys can be changed in the settings. */
export type ActionId =
  | "help" | "search" | "path" | "openFolder" | "quickOpen" | "paneB" | "prevFile" | "nextFile"
  | "palette" | "propSearch" | "proc" | "ships" | "settings" | "reload" | "hex" | "play" | "mute" | "zoomIn" | "zoomOut" | "zoomReset";

/** One remappable action: what it does (i18n key) and the keys it has out of the box. */
export interface Action {
  id: ActionId;
  label: Key;
  defaults: string[];
}

/** Every remappable action, in the order of the help window and the settings. */
export const ACTIONS: Action[] = [
  { id: "search", label: "keySearch", defaults: ["Ctrl+F", "/"] },
  { id: "path", label: "keyPath", defaults: ["Ctrl+L"] },
  { id: "openFolder", label: "keyOpenFolder", defaults: ["Ctrl+O"] },
  { id: "quickOpen", label: "keyQuickOpen", defaults: ["Ctrl+P"] },
  { id: "paneB", label: "keyPaneB", defaults: ["Ctrl+B"] },
  { id: "prevFile", label: "keyPrevFile", defaults: ["["] },
  { id: "nextFile", label: "keyNextFile", defaults: ["]"] },
  { id: "reload", label: "keyReload", defaults: ["F5"] },
  { id: "hex", label: "keyHex", defaults: ["H"] },
  { id: "play", label: "keyPlay", defaults: ["Space"] },
  { id: "mute", label: "keyMute", defaults: ["M"] },
  { id: "zoomIn", label: "keyZoomIn", defaults: ["Ctrl+=", "Ctrl++"] },
  { id: "zoomOut", label: "keyZoomOut", defaults: ["Ctrl+-"] },
  { id: "zoomReset", label: "keyZoomReset", defaults: ["Ctrl+0"] },
  { id: "propSearch", label: "keyPropSearch", defaults: ["Ctrl+Shift+F"] },
  { id: "proc", label: "keyProc", defaults: ["Ctrl+Shift+M"] },
  { id: "ships", label: "keyShips", defaults: ["Ctrl+Shift+V"] },
  { id: "palette", label: "keyPalette", defaults: ["Ctrl+Shift+P"] },
  { id: "settings", label: "keySettings", defaults: ["Ctrl+,"] },
  { id: "help", label: "keyHelp", defaults: ["F1", "?"] },
];

/** Keys that keep their job whatever the settings say (the tree, the players, the window). */
export const RESERVED = ["Left", "Right", "Up", "Down", "Shift+Left", "Shift+Right", "Alt+Left", "Alt+Right", "Alt+Up", "Backspace", "Escape", "F11", "Enter", "Tab", "Shift+Tab"];

const STORE = "adv.keys";
const MAX_COMBOS = 3;
const ARROWS: Record<string, string> = { ArrowLeft: "Left", ArrowRight: "Right", ArrowUp: "Up", ArrowDown: "Down", " ": "Space" };
const MODIFIERS = ["Control", "Alt", "Shift", "Meta", "AltGraph", "CapsLock"];

/** The text of a key press (`Ctrl+Shift+K`, `F5`, `/`); `null` for a lone modifier or a Meta combination. */
export function comboOf(e: Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">): string | null {
  if (MODIFIERS.includes(e.key) || e.metaKey || e.key === "Dead" || e.key === "Unidentified") return null;
  const raw = ARROWS[e.key] ?? e.key;
  const key = raw.length === 1 ? raw.toUpperCase() : raw;
  // Shift only tells letters apart: for a symbol or a digit the character already says it
  const letter = raw.length === 1 && raw.toLowerCase() !== raw.toUpperCase();
  const shift = e.shiftKey && (raw.length > 1 || letter);
  return [e.ctrlKey ? "Ctrl" : "", e.altKey ? "Alt" : "", shift ? "Shift" : "", key].filter(Boolean).join("+");
}

/** Whether a combination still works while the cursor is in a text field. */
export function worksWhileTyping(combo: string): boolean {
  return combo.startsWith("Ctrl+") || combo.startsWith("Alt+") || /^F\d+$/.test(combo);
}

/** The current keys of every action: the defaults, with the remembered changes over them. */
export function bindings(): Record<ActionId, string[]> {
  const out = Object.fromEntries(ACTIONS.map((a) => [a.id, [...a.defaults]])) as Record<ActionId, string[]>;
  try {
    const raw: unknown = JSON.parse(saved(STORE) ?? "{}");
    if (typeof raw !== "object" || raw === null) return out;
    for (const a of ACTIONS) {
      const own = (raw as Record<string, unknown>)[a.id];
      if (Array.isArray(own)) out[a.id] = own.filter((x): x is string => typeof x === "string" && x !== "" && x.length < 24).slice(0, MAX_COMBOS);
    }
  } catch {
    /* damaged storage: the defaults stay */
  }
  return out;
}

function store(map: Record<ActionId, string[]>): void {
  const changed: Record<string, string[]> = {};
  for (const a of ACTIONS) if (map[a.id].join("|") !== a.defaults.join("|")) changed[a.id] = map[a.id];
  save(STORE, JSON.stringify(changed));
}

/** What a key is taken by: `reserved`, another action, or `null` when it is free for `except`. */
export function conflictOf(combo: string, except: ActionId): ActionId | "reserved" | null {
  if (RESERVED.includes(combo)) return "reserved";
  const now = bindings();
  return ACTIONS.find((a) => a.id !== except && now[a.id].includes(combo))?.id ?? null;
}

/** Replaces all keys of one action; `false` (and nothing stored) when a key is reserved or taken. */
export function setBinding(id: ActionId, combos: string[]): boolean {
  const list = [...new Set(combos)].slice(0, MAX_COMBOS);
  if (list.some((c) => conflictOf(c, id) !== null)) return false;
  store({ ...bindings(), [id]: list });
  return true;
}

/** Puts one action (or all of them) back to the default keys. */
export function resetBindings(id?: ActionId): void {
  if (id === undefined) return void save(STORE, "{}");
  store({ ...bindings(), [id]: [...(ACTIONS.find((a) => a.id === id)?.defaults ?? [])] });
}

/** The action a key press is bound to, if any. */
export function actionFor(e: Pick<KeyboardEvent, "key" | "ctrlKey" | "altKey" | "shiftKey" | "metaKey">): ActionId | null {
  const combo = comboOf(e);
  if (combo === null) return null;
  const now = bindings();
  return ACTIONS.find((a) => now[a.id].includes(combo))?.id ?? null;
}

/** A combination as shown to the person (`Ctrl+-` reads better as `Ctrl+−`). */
export function showCombo(combo: string): string {
  return combo.replace(/\+-$/, "+−").replace(/^-$/, "−");
}
