// Full UI string tables (used by tests to check every key and translation across locales).
// Runtime app code uses `./format` and `./current.svelte` so only the active language loads.

import en from "./en.json";
import fr from "./fr.json";
import { type Language, type MessageKey, type Messages, formatMessage } from "./format";

export { type Language, type MessageKey, type Messages, elide, formatMessage, pickLanguage } from "./format";

/** Every UI string, by language. Each file must have every key of `en.json`. */
export const messages: Record<Language, Messages> = { en, fr };

/**
 * The string `key` in `language`, with each `{name}` replaced by `params[name]`, and the
 * word before a value elided when the language asks for it (see `elide`).
 */
export function translate(
  language: Language,
  key: MessageKey,
  params: Record<string, string | number> = {},
): string {
  return formatMessage(language, messages[language][key], params);
}
