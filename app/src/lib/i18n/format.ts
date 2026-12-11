// Pure i18n formatting, locale picking and dynamic catalog loading. No locale JSON is
// imported statically here, so the app loads only the active UI language at runtime.

import type en from "./en.json";

/** A language the UI is written in. */
export type Language = "en" | "fr";

/** The key of a UI string. */
export type MessageKey = keyof typeof en;

/** One full UI string catalog. */
export type Messages = Record<MessageKey, string>;

const LOADERS: Record<Language, () => Promise<{ default: Messages }>> = {
  en: () => import("./en.json"),
  fr: () => import("./fr.json"),
};

/** Loads the UI string catalog of `language` on demand. */
export async function loadLocale(language: Language): Promise<Messages> {
  return (await LOADERS[language]()).default;
}

/** The UI language for an OS locale such as `fr-FR` or `fr_CA.UTF-8`: French or English, else English. */
export function pickLanguage(locale: string): Language {
  const primary = locale.trim().toLowerCase().split(/[-_.@]/)[0];
  return primary === "fr" ? "fr" : "en";
}

/**
 * Formats `template` in `language`, replacing each `{name}` with `params[name]` and
 * eliding the word before a value when the language asks for it (see `elide`).
 */
export function formatMessage(
  language: Language,
  template: string,
  params: Record<string, string | number> = {},
): string {
  // Odd items are placeholder names, even items the text around them.
  const parts = template.split(/\{(\w+)\}/);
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
