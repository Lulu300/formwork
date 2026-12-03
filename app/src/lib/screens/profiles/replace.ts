// What giving a variant a new Word template changes that needs the user, after replacing
// its template or adding a language with its own: the fields matched at the same position
// (TPL-22), the fields it disables (TPL-20) and a body start it lacks (TPL-21), for the
// replace window and the editor's note after it (D10).

import type * as api from "$lib/api";

/** A field that took the place at the same position in the new template (TPL-22). */
export interface MatchedField {
  key: string;
  /** Its label, else its key. */
  label: string;
  /** Its target in the old template. */
  from: string;
  /** Its target in the new template. */
  to: string;
}

/** What a new template changes in a variant that the user should know or act on. */
export interface ReplaceSummary {
  /** The variant language, e.g. `en`. */
  lang: string;
  /** The template was replaced, or the language added with it. */
  action: "replaced" | "added";
  /** The fields matched at the same position, in mapping order: the user may undo each (TPL-22). */
  matched: MatchedField[];
  /** The labels of the fields whose place the new template lacks, in mapping order: they become disabled (TPL-20). */
  disabled: string[];
  /** The TPL-21 messages: the new template lacks where the profile starts the body. */
  bodyStart: string[];
}

/**
 * The summary of `replaced`, the result of replacing (or trying to replace) the template
 * of the variant `lang`, or of adding it with its own template (`action`); `labels` are
 * the field labels by key. `null` when the template changes nothing the user should know.
 */
export function replaceSummary(
  lang: string,
  replaced: api.Output<api.TemplateReport>,
  labels: Record<string, string>,
  action: ReplaceSummary["action"] = "replaced",
): ReplaceSummary | null {
  const label = (key: string) => labels[key] ?? key;
  const matched = replaced.value.matched.map((field) => ({
    key: field.key,
    label: label(field.key),
    from: field.moved_from ?? field.target,
    to: field.target,
  }));
  const disabled = replaced.value.lost.map((field) => label(field.key));
  const bodyStart = replaced.warnings.filter((warning) => warning.id === "TPL-21").map((warning) => warning.message);
  const any = matched.length > 0 || disabled.length > 0 || bodyStart.length > 0;
  return any ? { lang, action, matched, disabled, bodyStart } : null;
}

/**
 * What adding a language with its own template did to the fields copied from the variant
 * `source`, as a replace report: the fields whose target changed were matched at the same
 * position, the ones disabled since were lost.
 */
export function addedReport(
  source: Record<string, api.ProfileField>,
  added: Record<string, api.ProfileField>,
): api.TemplateReport {
  const report: api.TemplateReport = { found: [], matched: [], lost: [], new: {} };
  for (const [key, field] of Object.entries(added)) {
    const before = source[key];
    if (!before?.target || !field.target) continue;
    if (field.disabled && !before.disabled) report.lost.push({ key, target: field.target });
    else if (field.target !== before.target) {
      report.matched.push({ key, target: field.target, moved_from: before.target });
    } else report.found.push({ key, target: field.target });
  }
  return report;
}
