import { describe, expect, it } from "vitest";

import type * as api from "$lib/api";
import { type Language, type MessageKey, translate } from "$lib/i18n";
import { bakePlan, bakeRows, changeLines, changeRule, warningsOf, windowDraft, NO_RULES, type Rules, withRules } from "./bake";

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
    expect(changeRule({ kind: "toc_style", style: "TOC 4" })).toBe("toc_levels");
    expect(changeRule({ kind: "language", style: "Quote", from: "en-US", to: "fr-FR" })).toBeNull();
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
