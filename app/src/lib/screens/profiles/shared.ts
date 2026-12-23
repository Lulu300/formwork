// What several views of the Profiles tab show the same way: the kinds of template place,
// date format examples, and texts that agree with a count.

import * as api from "#lib/api/profiles.ts";
import type { MessageKey } from "#lib/i18n/index.ts";
import { t, uiLanguage } from "#lib/i18n/current.svelte.ts";
import { pluralRules } from "#lib/intl.ts";
import { FREE_TEXT } from "#lib/profiles/formats.ts";
import type { TargetKind } from "#lib/profiles/targets.ts";
import type { IconName } from "#lib/ui/Icon.svelte";

/** The icon and name of each kind of template place. */
export const PLACE_KINDS: Record<TargetKind, { icon: IconName; label: MessageKey }> = {
  cc: { icon: "control", label: "place.control" },
  prop: { icon: "property", label: "place.property" },
  text: { icon: "text", label: "place.text" },
  choice: { icon: "checkbox", label: "place.choice" },
};

/** How long a key waits after the last keystroke of its label before the engine writes it, in milliseconds. */
export const SLUG_DELAY = 200;

/** Today as an ISO date, the day the examples show. */
export const today = () => new Date().toISOString().slice(0, 10);

/**
 * Today written with each date format in the language `lang`, by format, as the engine
 * writes it; free text is named. A format the engine cannot write is left out.
 */
export async function dateExamples(formats: string[], lang: string): Promise<Record<string, string>> {
  const day = today();
  const written = await Promise.all(
    formats.map(async (format) => {
      if (format === FREE_TEXT) return [[format, t("fields.freeText")] as const];
      const example = await api.dateExample(day, format, lang).catch(() => null);
      return example ? [[format, example.value] as const] : [];
    }),
  );
  return Object.fromEntries(written.flat());
}

/**
 * The text `one` or `other` for `count` items, as the UI language agrees words with a
 * number (French: 0 and 1 are singular), with `{count}` and `params` filled in.
 */
export function plural(
  count: number,
  one: MessageKey,
  other: MessageKey,
  params: Record<string, string | number> = {},
): string {
  const rule = pluralRules(uiLanguage()).select(count);
  return t(rule === "one" ? one : other, { count, ...params });
}
