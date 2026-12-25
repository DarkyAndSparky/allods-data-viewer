import { createInstance, type i18n as I18n } from "i18next";
import { en as enBase } from "./i18n-en";
import { ru as ruBase } from "./i18n-ru";
import { hexEn } from "./i18n-hex-en";
import { hexRu } from "./i18n-hex-ru";
import { uxEn } from "./i18n-ux-en";
import { uxRu } from "./i18n-ux-ru";

const en = { ...enBase, ...hexEn, ...uxEn };
const ru = { ...ruBase, ...hexRu, ...uxRu };

/** Languages the interface is translated to. */
export type Lang = "en" | "ru";


/** Plural suffixes used by i18next. */
type PluralSuffix = "zero" | "one" | "two" | "few" | "many" | "other";

/** Every translatable string key; plural forms (`files_one`, `files_few`, ...) share one key. */
export type Key = keyof typeof en extends infer K
  ? K extends `${infer Base}_${PluralSuffix}`
    ? Base
    : K
  : never;

/** Raw resources, for tests and tooling. */
export const resources: Record<Lang, Record<string, string>> = { en, ru: ru as Record<string, string> };

/** One i18next instance per language, created once; initialisation is synchronous. */
const instances: Record<Lang, I18n> = { en: make("en"), ru: make("ru") };

function make(lng: Lang): I18n {
  const instance = createInstance();
  void instance.init({
    lng,
    fallbackLng: false,
    resources: { [lng]: { translation: resources[lng] } },
    // Text is always inserted with `textContent` or escaped by the caller.
    interpolation: { escapeValue: false },
    initAsync: false,
    returnNull: false,
  });
  return instance;
}

/** All translation keys, for tests and tooling. */
export const keys: Key[] = [
  ...new Set(Object.keys(en).map((k) => k.replace(/_(zero|one|two|few|many|other)$/, ""))),
] as Key[];

/** Pick a supported language from the browser's preference list, English by default. */
export function detectLang(languages: readonly string[]): Lang {
  for (const tag of languages) {
    const primary = tag.toLowerCase().split("-")[0];
    if (primary === "ru") return "ru";
    if (primary === "en") return "en";
  }
  return "en";
}

/**
 * Look up a string. Placeholders are written `{{name}}`; a numeric `count` value picks the
 * plural form of the language (`key_one`, `key_few`, `key_many`, `key_other`).
 */
export function t(lang: Lang, key: Key, values: Record<string, string | number> = {}): string {
  return instances[lang].t(key, values);
}

/** Same as [`t`]; kept for call sites that always pass values. */
export const tf = t;

/** The status bar text for the opened data: a game server (head `Server`) or game data, with or without a revision. */
export function gameStatusKey(v: { head: string; revision: string }): Key {
  if (v.head === "Server") return v.revision ? "statusServerRev" : "statusServer";
  return v.revision ? "statusGameRev" : "statusGame";
}
