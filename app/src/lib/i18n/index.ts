// UI strings: one JSON file per language, chosen from the OS locale.

import en from "./en.json";
import fr from "./fr.json";

/** A language the UI is written in. */
export type Language = "en" | "fr";

/** The key of a UI string. */
export type MessageKey = keyof typeof en;

/** Every UI string, by language. Each file must have every key of `en.json`. */
export const messages: Record<Language, Record<MessageKey, string>> = { en, fr };

/** The UI language for an OS locale such as `fr-FR` or `fr_CA.UTF-8`: French or English, else English. */
export function pickLanguage(locale: string): Language {
  const primary = locale.trim().toLowerCase().split(/[-_.@]/)[0];
  return primary === "fr" ? "fr" : "en";
}

/** Whether `key` names a UI string, e.g. an optional `field.<key>` label. */
export function isMessageKey(key: string): key is MessageKey {
  return Object.hasOwn(messages.en, key);
}

/** The string `key` in `language`, with each `{name}` replaced by `params[name]`. */
export function translate(
  language: Language,
  key: MessageKey,
  params: Record<string, string | number> = {},
): string {
  return messages[language][key].replace(/\{(\w+)\}/g, (placeholder, name: string) =>
    name in params ? String(params[name]) : placeholder,
  );
}
