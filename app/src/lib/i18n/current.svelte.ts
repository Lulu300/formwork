// The UI language of this window. Components read strings through `t`, which
// re-renders them when the language is set.

import { type Language, type MessageKey, isMessageKey, translate } from "./index";

let language = $state<Language>("en");

/** Sets the UI language. */
export function setLanguage(next: Language): void {
  language = next;
  document.documentElement.lang = next;
}

/** The string `key` in the UI language, with `{name}` placeholders filled from `params`. */
export function t(key: MessageKey, params?: Record<string, string | number>): string {
  return translate(language, key, params);
}

/** The label of a profile field: a translated name for the reserved keys, else the key itself. */
export function fieldLabel(key: string): string {
  const labelKey = `field.${key}`;
  return isMessageKey(labelKey) ? t(labelKey) : key;
}
