// What replacing a variant's Word template changes that needs the user: the fields it
// disables and a body start it lacks, for the replace window and the editor's note after
// it (D10, TPL-20, TPL-21).

import type * as api from "$lib/api";

/** What a template replace changes in a variant that the user should act on. */
export interface ReplaceSummary {
  /** The variant language, e.g. `en`. */
  lang: string;
  /** The labels of the fields whose place the new template lacks, in mapping order: they become disabled (TPL-20). */
  disabled: string[];
  /** The TPL-21 messages: the new template lacks where the profile starts the body. */
  bodyStart: string[];
}

/**
 * The summary of `replaced`, the result of replacing (or trying to replace) the template
 * of the variant `lang`; `labels` are the field labels by key. `null` when the replace
 * needs nothing from the user.
 */
export function replaceSummary(
  lang: string,
  replaced: api.Output<api.TemplateReport>,
  labels: Record<string, string>,
): ReplaceSummary | null {
  const disabled = replaced.value.lost.map((field) => labels[field.key] ?? field.key);
  const bodyStart = replaced.warnings.filter((warning) => warning.id === "TPL-21").map((warning) => warning.message);
  return disabled.length > 0 || bodyStart.length > 0 ? { lang, disabled, bodyStart } : null;
}
