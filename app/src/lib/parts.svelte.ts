// The "Outputs" filter of the session, shared by the Profiles list, the profile picker and
// the pin window like the search (WP-56 §3), and the built-in themes in the UI language.

import * as api from "./api/convert";
import { uiLanguage } from "./i18n/current.svelte";
import type { PartsFilter } from "./parts";

/** The "Outputs" filter: kept for the session, never saved. */
export const outputsFilter = $state<{ value: PartsFilter }>({ value: "all" });

/** The built-in themes read so far, and the language they are named in. */
const themes = $state<{ language: string | null; list: api.BuiltInTheme[] }>({ language: null, list: [] });
let reading: string | null = null;

/**
 * The built-in themes, the default first, named in the UI language: empty until read, and
 * read again when the language changes. Reactive.
 */
export function builtInThemes(): api.BuiltInTheme[] {
  const language = uiLanguage();
  if (themes.language !== language && reading !== language) {
    reading = language;
    void api.builtInThemes(language).then(
      (list) => {
        themes.list = list;
        themes.language = language;
      },
      () => {
        reading = null;
      },
    );
  }
  return themes.list;
}

/** The built-in theme `id`, if it is one. */
export function findTheme(id: string): api.BuiltInTheme | undefined {
  return builtInThemes().find((theme) => theme.id === id);
}
