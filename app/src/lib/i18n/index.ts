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

/**
 * The string `key` in `language`, with each `{name}` replaced by `params[name]`, and the
 * word before a value elided when the language asks for it (see `elide`).
 */
export function translate(
  language: Language,
  key: MessageKey,
  params: Record<string, string | number> = {},
): string {
  // Odd items are placeholder names, even items the text around them.
  const parts = messages[language][key].split(/\{(\w+)\}/);
  let text = parts[0];
  for (let index = 1; index < parts.length; index += 2) {
    const name = parts[index];
    if (name in params) {
      const value = String(params[name]);
      text = elide(language, text, value) + value;
    } else {
      text += `{${name}}`;
    }
    text += parts[index + 1];
  }
  return text;
}

/**
 * "de" as the last word of a text, before the value that follows it. French texts put "de"
 * only before names; "le" comes before dates, which never elide, so it is left alone.
 */
const ELIDABLE = /(^|[\s«(])(d)e $/iu;

/**
 * The start of a word that elides the one before it: a vowel, a `y` before a consonant, or
 * an `h` that French does not sound in common words (hôpital, habitat…). Other names with
 * an `h` are taken as aspirated, as most organization names are ("de Hachette").
 */
const ELIDING_START =
  /^(?:[aeiouàâäéèêëîïôöùûüœæ]|y[^aeiouy]|h(?:abit|armon|ebdo|[ée]berg|[ée]lic|[ée]rit|eur|isto|iver|omm|onn|onor|[ôo]pital|orai|orizon|orlog|ospi|[ôo]tel|uil|uma|umi|umo|yd|ygi|ymn|yp))/iu;

/**
 * `before` ready to be followed by `value`. In French, a last word "de" becomes "d’"
 * when `value` starts with a vowel or a mute h: "les profils d’Acme".
 * Unchanged in any other case and in English.
 */
export function elide(language: Language, before: string, value: string): string {
  if (language !== "fr" || !ELIDING_START.test(value)) return before;
  return before.replace(ELIDABLE, "$1$2’");
}
