import { describe, expect, it } from "vitest";

import type * as api from "$lib/api";
import { type Language, type MessageKey, translate } from "$lib/i18n";
import { bakePlan, bakeRows, changeLines, changeRules, REASONS, RULE_NAMES, warningsOf, windowDraft, NO_RULES, type Rules, withRules } from "./bake";

const tr = (lang: Language) => (key: MessageKey, params?: Record<string, string | number>) =>
  translate(lang, key, params);

/** A dry run of every rule, as the window reads it. */
function outcome(changes: Partial<api.BakeOutcome> = {}): api.BakeOutcome {
  return {
    changes: [],
    removed: [],
    kept: [{ rule: "table_width", reason: "tables" }],
    languages: [],
    layout: {},
    page_numbers: {},
    fields: null,
    output: null,
    ...changes,
  };
}

const draft: Rules = {
  layout: {
    tables: { split_rows: false },
    headings: { page_break_before: [1], keep_with_next: true },
    widow_control: true,
  },
  pageNumbers: { enabled: true },
};

describe("bake rows", () => {
  it("groups the template changes by rule, in the order of the Layout tab", () => {
    const baked = outcome({
      changes: [
        { kind: "doc_defaults", on: true },
        { kind: "style", style: "heading 1", property: "keep_with_next", on: true },
        { kind: "style", style: "heading 1", property: "keep_lines", on: true },
        { kind: "style", style: "heading 1", property: "page_break_before", on: true },
        { kind: "language", style: "Quote", from: "en-US", to: "fr-FR" },
      ],
      removed: ["page_break_before", "keep_with_next", "toc_levels"],
    });
    const rows = bakeRows(baked);
    expect(rows.map((row) => [row.rule, row.changes.length, row.removed])).toEqual([
      ["page_break_before", 1, true],
      ["keep_with_next", 2, true],
      // Changed but still needed (LAY-11), and redundant without a change.
      ["widow_control", 1, false],
      ["toc_levels", 0, true],
    ]);
    expect(changeRules({ kind: "toc_style", style: "TOC 4" }, baked)).toEqual(["toc_levels"]);
    expect(changeRules({ kind: "language", style: "Quote", from: "en-US", to: "fr-FR" }, baked)).toEqual([]);
  });

  it("puts the 4.7 rules in the tab's order, the body style with each body rule baked", () => {
    const baked = outcome({
      changes: [
        { kind: "body_style" },
        { kind: "heading_numbering", on: false },
        { kind: "table_borders", style: "Table Grid" },
      ],
      removed: ["justify", "line_spacing", "heading_numbering", "table_borders"],
      kept: [
        { rule: "cell_padding", reason: "tables" },
        { rule: "image_align", reason: "images" },
        { rule: "captions", reason: "images" },
      ],
    });
    expect(bakeRows(baked).map((row) => [row.rule, row.changes.map((change) => change.kind)])).toEqual([
      ["table_borders", ["table_borders"]],
      ["heading_numbering", ["heading_numbering"]],
      ["justify", ["body_style"]],
      ["line_spacing", ["body_style"]],
    ]);
    const lines = (rule: api.LayoutKey) =>
      changeLines(bakeRows(baked).find((row) => row.rule === rule)?.changes ?? [], "fr", tr("fr"));
    expect(lines("table_borders")).toEqual(["Table Grid : bordures par défaut"]);
    expect(lines("heading_numbering")).toEqual(["Styles de titre : plus numérotés"]);
    expect(lines("line_spacing")).toEqual(["Style Formwork Body"]);
    // Captions (LAY-19) stay in the profile, as the other picture rules.
    const kept = baked.kept.map((rule) => `${tr("fr")(RULE_NAMES[rule.rule])}: ${tr("fr")(REASONS[rule.reason])}`);
    expect(kept.at(-1)).toBe(
      "Légendes: Formwork applique cette règle à chaque image qu’il écrit : aucun modèle ne peut la porter.",
    );
  });

  // The 4.7 rules move between records by their nested keys, a padding pair as one rule.
  it("lay_15 lay_17 moves a 4.7 rule as one value, the padding pair included", () => {
    const rules: Rules = {
      layout: {
        tables: { cell_padding: { horizontal: "0.2cm" }, borders: "grid" },
        body: { first_line_indent: "1cm", justify: true },
        images: { captions: true },
      },
      pageNumbers: {},
    };
    expect(withRules(NO_RULES, rules, ["cell_padding", "justify", "captions"])).toEqual({
      layout: { tables: { cell_padding: { horizontal: "0.2cm" } }, body: { justify: true }, images: { captions: true } },
      pageNumbers: {},
    });
    expect(withRules(rules, NO_RULES, ["cell_padding", "table_borders", "first_line_indent", "justify"]).layout).toEqual({
      images: { captions: true },
    });
  });

  // The 4.12 rules stay in the profile, each with its reason (LAY-20, LAY-21).
  it("lay_20 lay_21 moves the 4.12 rules and names why they stay", () => {
    const rules: Rules = { layout: { tables: { align_numbers: true }, lists: { keep_with_intro: true } }, pageNumbers: {} };
    expect(withRules(NO_RULES, rules, ["align_numbers"]).layout).toEqual({ tables: { align_numbers: true } });
    expect(withRules(rules, NO_RULES, ["keep_with_intro"]).layout).toEqual({ tables: { align_numbers: true } });
    const reason = (rule: api.LayoutKey, why: api.KeptReason) => `${tr("en")(RULE_NAMES[rule])}: ${tr("en")(REASONS[why])}`;
    expect(reason("align_numbers", "tables")).toBe(
      "Right-align numbers: Formwork writes it on each table it makes: no template can carry it.",
    );
    expect(reason("keep_with_intro", "lists")).toBe(
      "Keep a list with its introduction: Formwork writes it on each list it makes, by its length: no style can carry it.",
    );
  });
});

describe("bake plan", () => {
  it("bakes every rule but the excluded ones, which the variant keeps as edited", () => {
    // The dry run of every rule: all but the table rule leave the profile.
    const dry = outcome({
      removed: ["page_break_before", "keep_with_next", "widow_control", "page_numbers"],
      layout: { tables: { split_rows: false } },
    });
    const { request, after } = bakePlan(draft, dry, ["keep_with_next", "page_numbers"], ["heading 3"]);
    expect(request).toEqual({
      layout: { tables: { split_rows: false }, headings: { page_break_before: [1] }, widow_control: true },
      pageNumbers: {},
      align: ["heading 3"],
    });
    expect(after).toEqual({
      layout: { tables: { split_rows: false }, headings: { keep_with_next: true } },
      pageNumbers: { enabled: true },
    });
    // Nothing excluded: the variant keeps what the dry run keeps.
    expect(bakePlan(draft, dry, [], []).after).toEqual({ layout: dry.layout, pageNumbers: {} });
  });

  it("moves single rules between records and drops empty groups", () => {
    const without = withRules(draft, NO_RULES, ["split_rows", "widow_control"]);
    expect(without.layout).toEqual({ headings: { page_break_before: [1], keep_with_next: true } });
    const back = withRules(without, draft, ["split_rows"]);
    expect(back.layout.tables).toEqual({ split_rows: false });
    // A heading rule moves alone, next to the others of its group.
    const after: Rules = { layout: { headings: { page_break_after: [2] } }, pageNumbers: {} };
    expect(withRules(draft, after, ["page_break_after"]).layout.headings).toEqual({
      page_break_before: [1],
      page_break_after: [2],
      keep_with_next: true,
    });
    // The source is never changed.
    expect(draft.layout.widow_control).toBe(true);
  });
});

describe("window draft", () => {
  it("adds the rules and styles of a pending bake that the variant no longer sets", () => {
    const pending: api.BakeRequest = { ...draft, align: ["Quote"] };
    // After the first confirm, the variant keeps the table rule and a later edit.
    const current: Rules = { layout: { tables: { split_rows: false }, widow_control: false }, pageNumbers: {} };
    const started = windowDraft(current, pending);
    expect(started.align).toEqual(["Quote"]);
    expect(started.rules.layout).toEqual({
      tables: { split_rows: false },
      headings: { page_break_before: [1], keep_with_next: true },
      // The later edit wins.
      widow_control: false,
    });
    expect(started.rules.pageNumbers).toEqual({ enabled: true });
    expect(windowDraft(current, undefined)).toEqual({ rules: current, align: [] });
  });

  it("keeps the rules turned off", () => {
    const off: Rules = { layout: { ...draft.layout, enabled: false }, pageNumbers: {} };
    expect(windowDraft(off, undefined).rules.layout).toEqual(off.layout);
    const pending: api.BakeRequest = { layout: off.layout, pageNumbers: {}, align: ["Quote"] };
    expect(windowDraft({ layout: { enabled: false }, pageNumbers: {} }, pending).rules.layout).toEqual(off.layout);
    // A bake of nothing but a language keeps them off in the variant.
    const dry = outcome({ layout: off.layout, kept: [{ rule: "page_break_before", reason: "turned_off" }] });
    expect(bakePlan(off, dry, [], ["Quote"]).after.layout).toEqual(off.layout);
  });
});

describe("warnings", () => {
  it("go with the page numbers, or before the rules", () => {
    const warning = (id: string) => ({ id, message: id, location: null });
    const all = [warning("LAY-08"), warning("TPL-15"), warning("LAY-06")];
    expect(warningsOf(all, "page_numbers").map((w) => w.id)).toEqual(["LAY-08", "LAY-06"]);
    expect(warningsOf(all, null).map((w) => w.id)).toEqual(["TPL-15"]);
    expect(warningsOf(all, "widow_control")).toEqual([]);
  });
});

describe("change lines", () => {
  it("name the styles as Word shows them, and share a line for the same change", () => {
    const style = (name: string, on = false): api.BakeChange & { kind: "style" } => ({
      kind: "style",
      style: name,
      property: "keep_with_next",
      on,
    });
    const fr = tr("fr");
    expect(changeLines([style("heading 1"), style("heading 2"), style("Quote", true)], "fr", fr)).toEqual([
      "Titre 1, Titre 2 : lié au suivant, Non",
      "Citation : lié au suivant, Oui",
    ]);
    const breaks: api.BakeChange & { kind: "style" } = { ...style("heading 1", true), property: "page_break_before" };
    expect(changeLines([breaks], "en", tr("en"))).toEqual(["Heading 1: page break before, Yes"]);
    expect(changeLines([{ kind: "doc_defaults", on: false }], "fr", fr)).toEqual([
      "Paramètres par défaut du document : contrôle des veuves et orphelines, Non",
    ]);
    expect(
      changeLines([{ kind: "toc_levels", levels: 4 }, { kind: "toc_style", style: "TOC 4" }], "fr", fr),
    ).toEqual(["Table des matières : niveaux 1 à 4", "Style TM 4 ajouté"]);
  });
});
