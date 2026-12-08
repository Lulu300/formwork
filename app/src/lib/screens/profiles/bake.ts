// The logic of the "Bake into the template" window of the Layout tab (L5), apart from the
// UI: the rules it offers with their template changes, the rules that stay in the
// profile, what a bake of the chosen rules takes, and the rules the variant keeps after.

import type * as api from "$lib/api";
import type { Language, MessageKey } from "$lib/i18n";
import { styleName } from "./layout";

/** A translation function, as `t` of the UI. */
type Translate = (key: MessageKey, params?: Record<string, string | number>) => string;

/** The layout rules of a variant, as a bake takes them. */
export interface Rules {
  layout: api.Layout;
  pageNumbers: api.PageNumbers;
}

/** No rule set. */
export const NO_RULES: Rules = { layout: {}, pageNumbers: {} };

/** Every rule, in the order the window lists them. */
const RULES: api.LayoutKey[] = [
  "table_width",
  "split_rows",
  "page_break_before",
  "page_break_after",
  "keep_with_next",
  "widow_control",
  "toc_levels",
  "page_numbers",
];

/** Where each rule of the `layout` record is: its group and, inside it, its key. */
const LAYOUT_PATHS: Record<Exclude<api.LayoutKey, "page_numbers">, [string] | [string, string]> = {
  table_width: ["tables", "width"],
  split_rows: ["tables", "split_rows"],
  page_break_before: ["headings", "page_break_before"],
  page_break_after: ["headings", "page_break_after"],
  keep_with_next: ["headings", "keep_with_next"],
  widow_control: ["widow_control"],
  toc_levels: ["toc_levels"],
};

/** The name of each rule, as the Layout tab shows it. */
export const RULE_NAMES: Record<api.LayoutKey, MessageKey> = {
  table_width: "layout.tableWidth",
  split_rows: "layout.splitRows",
  page_break_before: "layout.pageBreaks",
  page_break_after: "layout.pageBreaksAfter",
  keep_with_next: "layout.keepWithNext",
  widow_control: "layout.widowControl",
  toc_levels: "layout.tocLevels",
  page_numbers: "layout.pageNumbers",
};

/** Why a rule stays in the profile. */
export const REASONS: Record<api.KeptReason, MessageKey> = {
  tables: "bake.reasonTables",
  break_after: "bake.reasonBreakAfter",
  no_template_toc: "bake.reasonNoToc",
  turned_off: "bake.reasonOff",
  depends_on_document: "bake.reasonCover",
  not_applied: "bake.reasonNotApplied",
  still_needed: "bake.reasonStillNeeded",
};

const PROPERTIES: Record<api.StyleProperty, MessageKey> = {
  page_break_before: "bake.pageBreak",
  keep_with_next: "bake.keepNext",
  keep_lines: "bake.keepLines",
  widow_control: "bake.widows",
};

/** The rule a template change comes from; `null` for a language change, which is no rule. */
export function changeRule(change: api.BakeChange): api.LayoutKey | null {
  switch (change.kind) {
    case "style":
      return change.property === "keep_lines" ? "keep_with_next" : change.property;
    case "doc_defaults":
      return "widow_control";
    case "toc_levels":
    case "toc_style":
      return "toc_levels";
    case "page_numbers":
      return "page_numbers";
    case "language":
    case "language_kept":
      return null;
  }
}

/** A template change that comes from a rule: all but the language changes. */
export type RuleChange = Exclude<api.BakeChange, { kind: "language" | "language_kept" }>;

/** A rule the window offers to bake: its template changes, and whether it leaves the profile. */
export interface BakeRow {
  rule: api.LayoutKey;
  changes: RuleChange[];
  /** The template then does what it asks: the rule leaves the profile. */
  removed: boolean;
}

/**
 * The rules a bake changes the template for or removes from the profile, in the order of
 * the Layout tab. A rule that changes the template but stays (LAY-11) is listed too.
 */
export function bakeRows(outcome: api.BakeOutcome): BakeRow[] {
  return RULES.flatMap((rule) => {
    const changes = outcome.changes.filter(
      (change): change is RuleChange => changeRule(change) === rule,
    );
    const removed = outcome.removed.includes(rule);
    return changes.length > 0 || removed ? [{ rule, changes, removed }] : [];
  });
}

/** A copy of plain data, without the editor's reactive proxies. */
const copy = <T>(value: T): T => JSON.parse(JSON.stringify(value ?? {})) as T;

/** `rules` with each rule of `keys` as `from` has it: set as there, removed when unset there. */
export function withRules(rules: Rules, from: Rules, keys: api.LayoutKey[]): Rules {
  const layout = copy(rules.layout) as Record<string, unknown>;
  let pageNumbers = copy(rules.pageNumbers);
  const source = copy(from.layout) as Record<string, Record<string, unknown> | unknown>;
  for (const key of keys) {
    if (key === "page_numbers") {
      pageNumbers = copy(from.pageNumbers);
      continue;
    }
    const [group, name] = LAYOUT_PATHS[key];
    if (name === undefined) {
      if (source[group] === undefined) delete layout[group];
      else layout[group] = source[group];
      continue;
    }
    const inner = { ...(layout[group] as Record<string, unknown> | undefined) };
    const value = (source[group] as Record<string, unknown> | undefined)?.[name];
    if (value === undefined) delete inner[name];
    else inner[name] = value;
    if (Object.keys(inner).length > 0) layout[group] = inner;
    else delete layout[group];
  }
  return { layout: layout as api.Layout, pageNumbers };
}

/** The warnings of the page numbers: a number that cannot change, or a text that goes. */
const PAGE_WARNINGS = ["LAY-06", "LAY-07", "LAY-08"];

/**
 * The warnings of a dry run that the window shows with the rule `rule`: those of the page
 * numbers with `page_numbers`, the others with `null`, before the rules.
 */
export function warningsOf(warnings: api.Warning[], rule: api.LayoutKey | null): api.Warning[] {
  const page = (warning: api.Warning) => PAGE_WARNINGS.includes(warning.id);
  if (rule === "page_numbers") return warnings.filter(page);
  return rule === null ? warnings.filter((warning) => !page(warning)) : [];
}

/** Whether `rules` set the rule `key`. */
function isSet(rules: Rules, key: api.LayoutKey): boolean {
  const only = withRules(NO_RULES, rules, [key]);
  return Object.keys(only.layout).length > 0 || Object.keys(only.pageNumbers).length > 0;
}

/**
 * The rules a bake window starts from: the variant's records as edited, `enabled`
 * included, and, when a bake of that language is pending, the rules it bakes that the
 * variant no longer sets, with the styles it aligns. Confirming again then replaces the
 * pending bake with one that holds both, so a reopened window never loses what the first
 * one took; dropping the pending bake gives the variant these rules back.
 */
export function windowDraft(current: Rules, pending: api.BakeRequest | undefined): { rules: Rules; align: string[] } {
  const rules = withRules(current, NO_RULES, []);
  if (!pending) return { rules, align: [] };
  const baked: Rules = { layout: pending.layout, pageNumbers: pending.pageNumbers };
  const restored = RULES.filter((key) => !isSet(current, key) && isSet(baked, key));
  return { rules: withRules(rules, baked, restored), align: [...pending.align] };
}

/**
 * What a bake of the rules `draft` holds, all but `excluded`, takes, and the rules the
 * variant keeps after it: those `outcome`, the dry run of every rule, keeps, and the
 * excluded ones as the draft has them. A rule's bake does not depend on the others.
 */
export function bakePlan(
  draft: Rules,
  outcome: api.BakeOutcome,
  excluded: api.LayoutKey[],
  align: string[],
): { request: api.BakeRequest; after: Rules } {
  const baked = withRules(draft, NO_RULES, excluded);
  const kept = { layout: outcome.layout, pageNumbers: outcome.page_numbers };
  return {
    request: { layout: baked.layout, pageNumbers: baked.pageNumbers, align },
    after: withRules(kept, draft, excluded),
  };
}

/**
 * The template changes of a rule as lines of the window, styles named as Word shows them
 * in `lang`: the styles that get the same property and value share one line.
 */
export function changeLines(changes: RuleChange[], lang: Language, t: Translate): string[] {
  const value = (on: boolean) => t(on ? "layout.yes" : "layout.no");
  const lines: string[] = [];
  const styles = new Map<string, { property: api.StyleProperty; on: boolean; names: string[] }>();
  for (const change of changes) {
    switch (change.kind) {
      case "style": {
        const key = `${change.property}:${change.on}`;
        const group = styles.get(key) ?? { property: change.property, on: change.on, names: [] };
        group.names.push(styleName(change.style, lang));
        if (!styles.has(key)) {
          styles.set(key, group);
          lines.push(key);
        }
        break;
      }
      case "doc_defaults":
        lines.push(t("bake.defaultsChange", { property: t("bake.widows"), value: value(change.on) }));
        break;
      case "toc_levels":
        lines.push(t("bake.tocChange", { count: change.levels }));
        break;
      case "toc_style":
        lines.push(t("bake.tocStyle", { style: styleName(change.style, lang) }));
        break;
      case "page_numbers":
        lines.push(t("bake.pageNumbersChange"));
        break;
    }
  }
  // Each style group takes the place of its first change.
  return lines.map((line) => {
    const group = styles.get(line);
    if (!group) return line;
    return t("bake.styleChange", {
      style: group.names.join(", "),
      property: t(PROPERTIES[group.property]),
      value: value(group.on),
    });
  });
}
