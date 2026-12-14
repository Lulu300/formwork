// The UI language of this window. Components read strings through `t`, which
// re-renders them when the language is loaded or switched. Only the active language's
// catalog is kept in memory.

import { type Language, type MessageKey, type Messages, elide, formatMessage, loadLocale } from "./format";

let language = $state<Language>("en");
let catalog = $state.raw<Messages | null>(null);
let loading = 0;

/**
 * Loads the catalog for `next` and switches the UI language to it, dropping any earlier
 * language's catalog so only one locale stays in memory.
 */
export async function loadLanguage(next: Language): Promise<void> {
  const token = ++loading;
  const loaded = await loadLocale(next);
  if (token !== loading) return;
  catalog = loaded;
  language = next;
  if (typeof document !== "undefined") document.documentElement.lang = next;
}

/** The UI language. Reactive: it changes when the language is set. */
export function uiLanguage(): Language {
  return language;
}

/** Whether `key` names a UI string in the loaded catalog. */
export function isMessageKey(key: string): key is MessageKey {
  return catalog !== null && Object.hasOwn(catalog, key);
}

/** The string `key` in the UI language, with `{name}` placeholders filled from `params`. */
export function t(key: MessageKey, params?: Record<string, string | number>): string {
  const template = catalog?.[key];
  return template === undefined ? "" : formatMessage(language, template, params);
}

/**
 * `before` ready to be followed by `value` in the UI language, for a text split around a
 * value shown apart: "Seuls les profils d’" before a bold "Acme" (see `elide`).
 */
export function elided(before: string, value: string): string {
  return elide(language, before, value);
}

/** The label of a profile field: a translated name for the reserved keys, else the key itself. */
export function fieldLabel(key: string): string {
  const labelKey = `field.${key}`;
  return isMessageKey(labelKey) ? t(labelKey) : key;
}
