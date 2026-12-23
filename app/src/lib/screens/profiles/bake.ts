// The logic of the "Bake into the template" window of the Layout tab, apart from the
// UI: the rules it offers with their template changes, the rules that stay in the
// profile, what a bake of the chosen rules takes, and the rules the variant keeps after.

import type {
  BakeChange,
  BakeOutcome,
  BakeRequest,
  KeptReason,
  Layout,
  LayoutKey,
  PageNumbers,
  StyleProperty,
} from "#lib/api/layout.ts";
import type { Warning } from "#lib/api/results.ts";
import type { Language, MessageKey } from "#lib/i18n/index.ts";
import { type EditorChange, styleName } from "./layout";

/** A translation function, as `t` of the UI. */
type Translate = (key: MessageKey, params?: Record<string, string | number>) => string;

/** The layout rules of a variant, as a bake takes them. */
export interface Rules {
  layout: Layout;
  pageNumbers: PageNumbers;
}

/** No rule set. */
export const NO_RULES: Rules = { layout: {}, pageNumbers: {} };

/** The body rules, which a bake moves into one style, `Formwork Body` (LAY-17). */
const BODY_RULES: LayoutKey[] = ["first_line_indent", "justify", "line_spacing"];

/** Every rule, in the order the window lists them: the order of the Layout tab. */
const RULES: LayoutKey[] = [
  "table_width",
  "split_rows",
  "cell_padding",
  "table_borders",
  "align_numbers",
  "page_break_before",
  "page_break_after",
  "keep_with_next",
  "heading_numbering",
  ...BODY_RULES,
  "keep_with_intro",
  "widow_control",
  "image_max_width",
  "image_align",
  "captions",
  "toc_levels",
  "page_numbers",
];

/** Where each rule of the `layout` record is: its group and, inside it, its key. */
const LAYOUT_PATHS: Record<Exclude<LayoutKey, "page_numbers">, [string] | [string, string]> = {
  table_width: ["tables", "width"],
  split_rows: ["tables", "split_rows"],
  cell_padding: ["tables", "cell_padding"],
  table_borders: ["tables", "borders"],
  align_numbers: ["tables", "align_numbers"],
  page_break_before: ["headings", "page_break_before"],
  page_break_after: ["headings", "page_break_after"],
  keep_with_next: ["headings", "keep_with_next"],
  heading_numbering: ["headings", "numbering"],
  first_line_indent: ["body", "first_line_indent"],
  justify: ["body", "justify"],
  line_spacing: ["body", "line_spacing"],
  keep_with_intro: ["lists", "keep_with_intro"],
  widow_control: ["widow_control"],
  image_max_width: ["images", "max_width"],
  image_align: ["images", "align"],
  captions: ["images", "captions"],
  toc_levels: ["toc_levels"],
};

/** The name of each rule, as the Layout tab shows it. */
export const RULE_NAMES: Record<LayoutKey, MessageKey> = {
  table_width: "layout.tableWidth",
  split_rows: "layout.splitRows",
  cell_padding: "layout.cellPadding",
  table_borders: "layout.borders",
  align_numbers: "layout.alignNumbers",
  page_break_before: "layout.pageBreaks",
  page_break_after: "layout.pageBreaksAfter",
  keep_with_next: "layout.keepWithNext",
  heading_numbering: "layout.numbering",
  first_line_indent: "layout.indent",
  justify: "layout.justify",
  line_spacing: "layout.lineSpacing",
  keep_with_intro: "layout.keepWithIntro",
  widow_control: "layout.widowControl",
  image_max_width: "layout.imageWidth",
  image_align: "layout.imageAlign",
  captions: "layout.captions",
  toc_levels: "layout.tocLevels",
  page_numbers: "layout.pageNumbers",
};

/** Why a rule stays in the profile. */
export const REASONS: Record<KeptReason, MessageKey> = {
  tables: "bake.reasonTables",
  no_table_style: "bake.reasonNoTableStyle",
  images: "bake.reasonImages",
  lists: "bake.reasonLists",
  break_after: "bake.reasonBreakAfter",
  no_template_toc: "bake.reasonNoToc",
  turned_off: "bake.reasonOff",
  depends_on_document: "bake.reasonCover",
  not_applied: "bake.reasonNotApplied",
  still_needed: "bake.reasonStillNeeded",
};

const PROPERTIES: Record<StyleProperty, MessageKey> = {
  page_break_before: "bake.pageBreak",
  keep_with_next: "bake.keepNext",
  keep_lines: "bake.keepLines",
  widow_control: "bake.widows",
};

/**
 * The rules a template change comes from; none for a language change, which is no rule.
 * The `Formwork Body` style holds every body rule: it goes with each one the bake
 * `outcome` names, removed or kept.
 */
export function changeRules(change: BakeChange, outcome: BakeOutcome): LayoutKey[] {
  switch (change.kind) {
    case "table_borders":
      return ["table_borders"];
    case "table_width":
      return ["table_width"];
    case "split_rows":
      return ["split_rows"];
    case "cell_padding":
      return ["cell_padding"];
    case "heading_numbering":
      return ["heading_numbering"];
    case "body_style": {
      const named = [...outcome.removed, ...outcome.kept.map((kept) => kept.rule)];
      const rules = BODY_RULES.filter((rule) => named.includes(rule));
      return rules.length > 0 ? rules : [BODY_RULES[0]];
    }
    case "style":
      return [change.property === "keep_lines" ? "keep_with_next" : change.property];
    case "doc_defaults":
      return ["widow_control"];
    case "toc_levels":
    case "toc_style":
      return ["toc_levels"];
    case "page_numbers":
      return ["page_numbers"];
    case "language":
    case "language_kept":
      return [];
  }
}

/** A template change that comes from a rule: all but the language changes. */
export type RuleChange = Exclude<BakeChange, { kind: "language" | "language_kept" }>;

/** A rule the window offers to bake: its template changes, and whether it leaves the profile. */
export interface BakeRow {
  rule: LayoutKey;
  changes: RuleChange[];
  /** The template then does what it asks: the rule leaves the profile. */
  removed: boolean;
}

/**
 * The rules a bake changes the template for or removes from the profile, in the order of
 * the Layout tab. A rule that changes the template but stays (LAY-11) is listed too.
 */
export function bakeRows(outcome: BakeOutcome): BakeRow[] {
  return RULES.flatMap((rule) => {
    const changes = outcome.changes.filter(
      (change): change is RuleChange => changeRules(change, outcome).includes(rule),
    );
    const removed = outcome.removed.includes(rule);
    return changes.length > 0 || removed ? [{ rule, changes, removed }] : [];
  });
}

const TABLE_STYLE_CHANGES = new Set<string>(["table_borders", "table_width", "split_rows", "cell_padding"]);

/** Whether a bake writes into the table style, which the template's own tables share (LAY-09). */
export const changesTableStyle = (rows: BakeRow[]): boolean =>
  rows.some((row) => row.changes.some((change) => TABLE_STYLE_CHANGES.has(change.kind)));

/** A copy of plain data, without the editor's reactive proxies. */
const copy = <T>(value: T): T => JSON.parse(JSON.stringify(value ?? {})) as T;

/** `rules` with each rule of `keys` as `from` has it: set as there, removed when unset there. */
export function withRules(rules: Rules, from: Rules, keys: LayoutKey[]): Rules {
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
  return { layout: layout as Layout, pageNumbers };
}

/** The warnings of the page numbers: a number that cannot change, or a text that goes. */
const PAGE_WARNINGS = ["LAY-06", "LAY-07", "LAY-08"];

/**
 * The warnings of a dry run that the window shows with the rule `rule`: those of the page
 * numbers with `page_numbers`, the others with `null`, before the rules.
 */
export function warningsOf(warnings: Warning[], rule: LayoutKey | null): Warning[] {
  const page = (warning: Warning) => PAGE_WARNINGS.includes(warning.id);
  if (rule === "page_numbers") return warnings.filter(page);
  return rule === null ? warnings.filter((warning) => !page(warning)) : [];
}

/** Whether `rules` set the rule `key`. */
function isSet(rules: Rules, key: LayoutKey): boolean {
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
export function windowDraft(current: Rules, pending: BakeRequest | undefined): { rules: Rules; align: string[] } {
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
  outcome: BakeOutcome,
  excluded: LayoutKey[],
  align: string[],
): { request: BakeRequest; after: Rules } {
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
  const styles = new Map<string, { property: StyleProperty; on: boolean; names: string[] }>();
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
      case "table_borders":
        lines.push(t("bake.bordersChange", { style: styleName(change.style, lang) }));
        break;
      case "table_width": {
        const width = t(change.width === "page" ? "bake.widthPage" : "bake.widthContent");
        lines.push(t("bake.widthChange", { style: styleName(change.style, lang), width }));
        break;
      }
      case "split_rows":
        lines.push(t("bake.splitChange", { style: styleName(change.style, lang), value: value(change.split) }));
        break;
      case "cell_padding":
        lines.push(t("bake.paddingChange", { style: styleName(change.style, lang) }));
        break;
      case "body_style":
        lines.push(t("bake.bodyStyle"));
        break;
      case "heading_numbering":
        lines.push(t(change.on ? "bake.numberingChange" : "bake.numberingRemoved"));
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

/** The unsaved changes of the editor a bake does not see: all but the layout and the pending bakes, which it takes as edited. */
export function unseenChanges(changes: EditorChange[]): EditorChange[] {
  return changes.filter((change) => change.kind !== "layout" && change.kind !== "bake");
}

/** What the window offers and what is ticked in it, for `blockedReason`. */
export interface Choice {
  rows: BakeRow[];
  /** The rules that stay in the profile whatever is ticked. */
  kept: number;
  /** The styles in another language the window lists. */
  languages: number;
  excluded: LayoutKey[];
  align: string[];
  rulesOn: boolean;
}

/**
 * Why "Bake" is disabled once the dry run is read, or `null` when a rule or a style is
 * ticked: nothing is ticked, no rule can go into the template, or there is nothing to bake.
 */
export function blockedReason(choice: Choice): MessageKey | null {
  const { rows, kept, languages, excluded, align, rulesOn } = choice;
  if (rows.some((row) => !excluded.includes(row.rule)) || align.length > 0) return null;
  if (rows.length > 0) return languages > 0 ? "bake.blockedUnticked" : "bake.blockedUntickedRules";
  if (languages > 0) return "bake.blockedStylesOnly";
  if (!rulesOn) return "bake.blockedOff";
  return kept > 0 ? "bake.blockedKept" : "bake.blockedNoRules";
}
