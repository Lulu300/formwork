// What giving a variant a new Word template changes that needs the user, after replacing
// its template or adding a language with its own: the fields matched at the same position
// (TPL-22), the fields it disables (TPL-20) and a body start it lacks (TPL-21), for the
// replace window and the editor's note after it; and, after a replace or a copy from
// another language (TPL-36), the check of the new template until the user keeps it or goes
// back (TPL-23).

import type { Output, Warning } from "#lib/api/results.ts";
import type { ReplacedField, TemplateCheck, TemplateReport } from "#lib/api/templates.ts";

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
  /** The fields matched at the same position, in mapping order: the user may undo each (TPL-22). */
  matched: MatchedField[];
  /** The labels of the fields whose place the new template lacks, in mapping order: they become disabled (TPL-20). */
  disabled: string[];
  /** The TPL-21 messages: the new template lacks where the profile starts the body. */
  bodyStart: string[];
  /** The labels of the fields Formwork marked in the new copy of the template, in mapping order (TPL-28). */
  marked: string[];
}

/**
 * The summary of `replaced`, the result of replacing (or trying to replace) the template
 * of the variant `lang`, or of adding it with its own template; `labels` are the field
 * labels by key. `null` when the template changes nothing the user should know.
 */
export function replaceSummary(
  lang: string,
  replaced: Output<TemplateReport>,
  labels: Record<string, string>,
): ReplaceSummary | null {
  const label = (key: string) => labels[key] ?? key;
  const matched = matchedFields(replaced.value.matched, labels);
  // The fields lost to the new template, or that the first Word template of a language has no place for.
  const disabled = [...replaced.value.lost.map((field) => field.key), ...(replaced.value.disabled ?? [])].map(label);
  const bodyStart = replaced.warnings.filter((warning) => warning.id === "TPL-21").map((warning) => warning.message);
  const marked = (replaced.value.marked ?? []).map(label);
  const any = matched.length > 0 || disabled.length > 0 || bodyStart.length > 0 || marked.length > 0;
  return any ? { lang, matched, disabled, bodyStart, marked } : null;
}

/** The fields of `fields` matched at the same position, named by their `labels`, else their key. */
function matchedFields(fields: ReplacedField[], labels: Record<string, string>): MatchedField[] {
  return fields.map((field) => ({
    key: field.key,
    label: labels[field.key] ?? field.key,
    from: field.moved_from ?? field.target,
    to: field.target,
  }));
}

/** The check of a variant's new template, shown until the user keeps it or goes back (TPL-23). */
export interface PendingCheck {
  /** The variant language, e.g. `en`. */
  lang: string;
  check: TemplateCheck;
  /** The fields matched at the same position, in mapping order, until each is undone. */
  matched: MatchedField[];
  /** Each match can be undone: the rows of before the replace are known, which a restart forgets. */
  undoable: boolean;
  /** The labels of the fields Formwork marked in the new copy; unknown after a restart. */
  marked: string[];
  /** After a copy from another language, the warning on its texts still in that language (TPL-36); unknown after a restart. */
  untranslated: Warning | null;
}

/** The check `check` of the new template of the variant `lang`, its fields named by their `labels`. */
export function pendingCheck(
  lang: string,
  check: TemplateCheck,
  labels: Record<string, string>,
  undoable: boolean,
  marked: string[] = [],
  untranslated: Warning | null = null,
): PendingCheck {
  return {
    lang,
    check,
    matched: matchedFields(check.matched, labels),
    undoable,
    marked: marked.map((key) => labels[key] ?? key),
    untranslated,
  };
}
