import { describe, expect, it } from "vitest";

import type * as api from "$lib/api";
import { type Language, type MessageKey, translate } from "$lib/i18n";
import {
  coverReached,
  formatSample,
  pageNoEffect,
  pageNumberChips,
  pageShared,
  toPageNumbers,
  toPageRows,
  type LayoutRows,
  layoutChanges,
  noEffect,
  pageBreakChip,
  prefilledLevels,
  ruleChip,
  styleName,
  tableChip,
  tocBreakChip,
  tocBreakNoEffect,
  tocChip,
  toLayout,
  toRows,
} from "./layout";

const tr = (lang: Language) => (key: MessageKey, params?: Record<string, string | number>) =>
  translate(lang, key, params);
const fr = tr("fr");
const en = tr("en");

const unset: api.RuleReport = { state: "unset", sources: [] };
const style = (name: string): api.RuleSource => ({ kind: "style", name });
const on = (...names: string[]): api.RuleReport => ({ state: "on", sources: names.map(style) });
const off = (...names: string[]): api.RuleReport => ({ state: "off", sources: names.map(style) });

/** A report where the template says nothing, with `changes`. */
function report(changes: Partial<api.LayoutReport> = {}): api.LayoutReport {
  return {
    table_width: unset,
    split_rows: unset,
    page_break_before: Array.from({ length: 6 }, () => unset),
    keep_with_next: unset,
    widow_control: unset,
    toc_levels: null,
    page_break_after_toc: unset,
    outside_body: [],
    page_numbers: null,
    ...changes,
  };
}

/** A report whose template breaks before `heading 1` only. */
const breaksBeforeH1 = () =>
  report({ page_break_before: [on("heading 1"), unset, unset, unset, unset, unset] });

const rows = (changes: Partial<LayoutRows>): LayoutRows => ({ ...toRows(undefined), ...changes });

describe("layout rows", () => {
  it("show unset rules as the template, and tables fit to their content", () => {
    expect(toRows(undefined)).toEqual({
      enabled: true,
      tableWidth: "content",
      splitRows: "template",
      pageBreaks: "template",
      levels: [],
      breaksAfter: false,
      afterLevels: [],
      keepWithNext: "template",
      widowControl: "template",
      tocLevels: null,
    });
    expect(toLayout(toRows(undefined))).toBeUndefined();
    // "Fit to content" is the default, so it is never written.
    expect(toRows({ tables: { width: "content" } }).tableWidth).toBe("content");
    expect(toLayout(toRows({ tables: { width: "content" } }))).toBeUndefined();
  });

  it("write every rule in every state", () => {
    expect(toLayout(rows({ tableWidth: "page" }))).toEqual({ tables: { width: "page" } });
    expect(toLayout(rows({ splitRows: "on" }))).toEqual({ tables: { split_rows: true } });
    expect(toLayout(rows({ splitRows: "off" }))).toEqual({ tables: { split_rows: false } });
    expect(toLayout(rows({ pageBreaks: "on", levels: [3, 1, 3] }))).toEqual({
      headings: { page_break_before: [1, 3] },
    });
    expect(toLayout(rows({ pageBreaks: "off", levels: [2] }))).toEqual({ headings: { page_break_before: [] } });
    expect(toLayout(rows({ pageBreaks: "template", levels: [2] }))).toBeUndefined();
    expect(toLayout(rows({ breaksAfter: true, afterLevels: [2, 1, 2] }))).toEqual({
      headings: { page_break_after: [1, 2] },
    });
    // No template breaks after a heading: "No" writes nothing (LAY-12).
    expect(toLayout(rows({ breaksAfter: false, afterLevels: [2] }))).toBeUndefined();
    expect(toLayout(rows({ keepWithNext: "on" }))).toEqual({ headings: { keep_with_next: true } });
    expect(toLayout(rows({ keepWithNext: "off" }))).toEqual({ headings: { keep_with_next: false } });
    expect(toLayout(rows({ widowControl: "on" }))).toEqual({ widow_control: true });
    expect(toLayout(rows({ widowControl: "off" }))).toEqual({ widow_control: false });
    expect(toLayout(rows({ tocLevels: 4 }))).toEqual({ toc_levels: 4 });
  });

  it("read back what they write, `[]` as No and a turned-off record kept off", () => {
    const full: api.Layout = {
      tables: { width: "page", split_rows: false },
      headings: { page_break_before: [1, 2], page_break_after: [3], keep_with_next: true },
      widow_control: false,
      toc_levels: 2,
    };
    expect(toLayout(toRows(full))).toEqual(full);
    expect(toRows({ headings: { page_break_before: [] } }).pageBreaks).toBe("off");
    expect(toRows({ headings: { page_break_before: [2] } })).toMatchObject({ pageBreaks: "on", levels: [2] });
    expect(toRows({ headings: { page_break_after: [] } })).toMatchObject({ breaksAfter: false, afterLevels: [] });
    expect(toLayout(toRows({ enabled: false }))).toEqual({ enabled: false });
  });

  it("turn every rule off and back on, keeping their values", () => {
    const off = toRows({ enabled: false, tables: { width: "page" }, widow_control: true });
    expect(off).toMatchObject({ enabled: false, tableWidth: "page", widowControl: "on" });
    expect(toLayout(off)).toEqual({ enabled: false, tables: { width: "page" }, widow_control: true });
    expect(toLayout({ ...off, enabled: true })).toEqual({ tables: { width: "page" }, widow_control: true });
  });

  it("start Yes from the levels the template already breaks before, else level 1", () => {
    const some = report({
      page_break_before: [on("heading 1"), { state: "mixed", sources: [] }, on("heading 3"), unset, off(), unset],
    });
    expect(prefilledLevels(some)).toEqual([1, 3]);
    expect(prefilledLevels(report())).toEqual([1]);
    expect(prefilledLevels(null)).toEqual([1]);
  });
});

describe("unsaved layout changes", () => {
  const variant = (layout?: api.Layout, options: api.VariantOptions = {}): api.Variant => ({
    template: "templates/fr.docx",
    body: null,
    fields: {},
    options,
    layout,
  });
  const family = (variants: Record<string, api.Variant>): api.ProfileFamily => ({
    id: "acme",
    name: "Acme",
    default_lang: "fr",
    variants,
  });

  it("name a variant whose page numbers changed", () => {
    const saved = family({ fr: variant() });
    const edited = family({ fr: { ...variant(), page_numbers: { enabled: true } } });
    expect(layoutChanges(saved, edited)).toEqual([{ kind: "layout", lang: "fr" }]);
  });

  it("name each variant whose layout or page break after the TOC changed", () => {
    const saved = family({ fr: variant(), en: variant() });
    expect(layoutChanges(saved, family({ fr: variant({ tables: { width: "content" } }), en: variant() }))).toEqual([]);
    expect(
      layoutChanges(saved, family({ fr: variant({ widow_control: true }), en: variant(undefined, { page_break_after_toc: false }) })),
    ).toEqual([
      { kind: "layout", lang: "fr" },
      { kind: "layout", lang: "en" },
    ]);
    // A variant added since is not compared.
    expect(layoutChanges(saved, family({ fr: variant(), de: variant({ toc_levels: 2 }) }))).toEqual([]);
  });
});

describe("layout chips", () => {
  it("show style names as Word shows them in the UI language", () => {
    expect(styleName("heading 1", "fr")).toBe("Titre 1");
    expect(styleName("Heading 2", "en")).toBe("Heading 2");
    expect(styleName("toc 3", "fr")).toBe("TM 3");
    expect(styleName("Title", "fr")).toBe("Titre");
    expect(styleName("Titre Acme", "fr")).toBe("Titre Acme");
  });

  it("say what the template does and where: on, off, unset or mixed", () => {
    expect(ruleChip(on("heading 1"), "fr", fr)).toEqual({ text: "Le modèle le fait déjà · style Titre 1", on: true });
    expect(ruleChip(on("heading 1"), "en", en).text).toBe("The template already does it · style Heading 1");
    expect(ruleChip({ state: "off", sources: [{ kind: "doc_defaults" }] }, "fr", fr)).toEqual({
      text: "Le modèle ne le fait pas · paramètres par défaut du document",
      on: false,
    });
    expect(ruleChip(unset, "fr", fr).text).toBe("Le modèle ne précise rien");
    expect(ruleChip({ state: "mixed", sources: [style("heading 1"), style("heading 2")] }, "fr", fr).text).toBe(
      "Le modèle le fait en partie · styles Titre 1, Titre 2",
    );
  });

  it("name the heading styles that break, else those that turn breaks off", () => {
    expect(pageBreakChip(breaksBeforeH1(), "fr", fr)).toEqual({
      text: "Le modèle le fait déjà · style Titre 1",
      on: true,
    });
    const none = report({ page_break_before: [off("heading 1"), unset, unset, unset, unset, unset] });
    expect(pageBreakChip(none, "fr", fr).text).toBe("Le modèle ne le fait pas · style Titre 1");
    expect(pageBreakChip(report(), "fr", fr).text).toBe("Le modèle ne précise rien");
  });

  it("give the sample tables as a hint only, never as done", () => {
    const tables = (width: api.RuleReport, split: api.RuleReport) => report({ table_width: width, split_rows: split });
    expect(tableChip("width", tables(on(), unset), fr)).toEqual({
      text: "Tableaux d’exemple du modèle : ajustés au contenu",
      on: false,
    });
    expect(tableChip("width", tables(off(), unset), fr).text).toBe("Tableaux d’exemple du modèle : pleine largeur");
    expect(tableChip("split", tables(off(), off()), en).text).toBe("Template sample tables: rows never split");
    expect(tableChip("split", tables(on(), { state: "mixed", sources: [] }), en).text).toBe(
      "Template sample tables: both",
    );
    // Sample tables whose rows set nothing, and no sample table at all, read apart.
    expect(tableChip("split", tables(on(), unset), fr).text).toBe("Le modèle ne précise rien");
    expect(tableChip("width", report(), fr).text).toBe("Pas de tableau d’exemple dans le modèle");
    expect(tableChip("split", report(), fr).text).toBe("Pas de tableau d’exemple dans le modèle");
  });

  it("give the TOC depth and the break after it", () => {
    const count = (n: number) => fr(n === 1 ? "layout.tocOne" : "layout.tocOther", { count: n });
    expect(tocChip(report(), fr, count).text).toBe("Pas de table des matières dans le modèle");
    expect(tocChip(report({ toc_levels: 3 }), fr, count)).toEqual({
      text: "Le modèle liste 3 niveaux · champ de la table des matières",
      on: true,
    });
    const broken = report({ toc_levels: 3, page_break_after_toc: { state: "on", sources: [{ kind: "page_break" }] } });
    expect(tocBreakChip(broken, "fr", fr).text).toBe("Le modèle le fait déjà · saut de page");
    expect(tocBreakChip(report({ toc_levels: 3 }), "fr", fr).text).toBe("Le modèle ne le fait pas");
  });
});

describe("choices with no effect", () => {
  it("are the page breaks the template already has, every level compared", () => {
    const template = breaksBeforeH1();
    expect(noEffect("pageBreaks", rows({ pageBreaks: "on", levels: [1] }), template)).toBe(true);
    expect(noEffect("pageBreaks", rows({ pageBreaks: "on", levels: [1, 2] }), template)).toBe(false);
    expect(noEffect("pageBreaks", rows({ pageBreaks: "off" }), template)).toBe(false);
    expect(noEffect("pageBreaks", rows({ pageBreaks: "off" }), report())).toBe(true);
    expect(noEffect("pageBreaks", rows({ pageBreaks: "template" }), template)).toBe(false);
  });

  it("are a keep or widow rule the template states, and the TOC depth it has", () => {
    expect(noEffect("keepWithNext", rows({ keepWithNext: "on" }), report({ keep_with_next: on("heading 1") }))).toBe(true);
    expect(noEffect("keepWithNext", rows({ keepWithNext: "off" }), report({ keep_with_next: off("heading 1") }))).toBe(true);
    // Unset is not off: Formwork's own heading styles keep with the next paragraph.
    expect(noEffect("keepWithNext", rows({ keepWithNext: "off" }), report())).toBe(false);
    const mixed = report({ widow_control: { state: "mixed", sources: [] } });
    expect(noEffect("widowControl", rows({ widowControl: "on" }), mixed)).toBe(false);
    expect(noEffect("widowControl", rows({ widowControl: "off" }), report({ widow_control: off("Normal") }))).toBe(true);
    expect(noEffect("tocLevels", rows({ tocLevels: 3 }), report({ toc_levels: 3 }))).toBe(true);
    expect(noEffect("tocLevels", rows({ tocLevels: null }), report({ toc_levels: 3 }))).toBe(false);
    expect(noEffect("keepWithNext", rows({ keepWithNext: "on" }), null)).toBe(false);
  });

  it("are none while the rules are turned off", () => {
    const off = rows({ enabled: false, pageBreaks: "on", levels: [1], keepWithNext: "on" });
    expect(noEffect("pageBreaks", off, breaksBeforeH1())).toBe(false);
    expect(noEffect("keepWithNext", off, report({ keep_with_next: on("heading 1") }))).toBe(false);
  });

  it("are the page break after a TOC that already breaks, while on", () => {
    const broken = report({ toc_levels: 3, page_break_after_toc: { state: "on", sources: [{ kind: "page_break" }] } });
    expect(tocBreakNoEffect(true, broken)).toBe(true);
    expect(tocBreakNoEffect(false, broken)).toBe(false);
    expect(tocBreakNoEffect(true, report({ toc_levels: 3 }))).toBe(false);
  });
});

describe("cover warnings", () => {
  const cover: api.OutsideBody = { level: 1, style: "heading 1", text: "Acme annual report" };
  const template = { ...breaksBeforeH1(), outside_body: [cover] };

  it("name the cover paragraphs of the levels Yes checks, and of the template breaks it removes", () => {
    expect(coverReached(rows({ pageBreaks: "on", levels: [1, 2] }), template)).toEqual([cover]);
    // Level 1 left unchecked: its template break goes, from the cover title too (LAY-03).
    expect(coverReached(rows({ pageBreaks: "on", levels: [2] }), template)).toEqual([cover]);
    // A level the template does not break before, left unchecked, changes nothing there.
    const deeper = { ...template, outside_body: [{ ...cover, level: 3 }] };
    expect(coverReached(rows({ pageBreaks: "on", levels: [2] }), deeper)).toEqual([]);
  });

  it("name none while the rules are turned off", () => {
    expect(coverReached(rows({ enabled: false, pageBreaks: "on", levels: [1] }), template)).toEqual([]);
  });

  it("name those whose break No removes, and none as the template", () => {
    expect(coverReached(rows({ pageBreaks: "off" }), template)).toEqual([cover]);
    expect(coverReached(rows({ pageBreaks: "off" }), { ...report(), outside_body: [cover] })).toEqual([]);
    expect(coverReached(rows({ pageBreaks: "template" }), template)).toEqual([]);
    expect(coverReached(rows({ pageBreaks: "on", levels: [1] }), null)).toEqual([]);
  });
});

describe("page numbers", () => {
  const custom: api.TemplatePageNumber = {
    part: "footer",
    format: "custom",
    position: "right",
    text: "Pg. 3 – Acme",
    alone: true,
  };

  it("read and write each setting, unset as the template", () => {
    expect(toPageRows(undefined)).toEqual({ enabled: "template", format: null, position: null });
    expect(toPageNumbers(toPageRows(undefined))).toBeUndefined();
    const full: api.PageNumbers = { enabled: true, format: "of_total", position: "center" };
    expect(toPageNumbers(toPageRows(full))).toEqual(full);
    expect(toPageNumbers({ enabled: "off", format: null, position: null })).toEqual({ enabled: false });
  });

  it("show page of total in the variant language", () => {
    expect(formatSample("page_of_total", "fr")).toBe("Page 3 sur 12");
    expect(formatSample("page_of_total", "fr-CA")).toBe("Page 3 sur 12");
    expect(formatSample("page_of_total", "fr_FR")).toBe("Page 3 sur 12");
    expect(formatSample("page_of_total", "fry")).toBe("Page 3 of 12");
    expect(formatSample("page_of_total", "en")).toBe("Page 3 of 12");
    expect(formatSample("of_total", "fr")).toBe("3 / 12");
  });

  it("say what the template shows, its own text included", () => {
    // Said once, on the first row.
    expect(pageNumberChips(report(), "fr", fr)).toEqual({
      enabled: { text: "Le modèle n’a pas de numéro de page", on: false },
      format: null,
      position: null,
    });
    const chips = pageNumberChips(report({ page_numbers: custom }), "fr", fr);
    expect(chips.enabled.text).toBe("Modèle : dans le pied de page");
    expect(chips.format?.text).toBe("Modèle : un texte à lui, « Pg. 3 – Acme »");
    expect(chips.position?.text).toBe("Modèle : à droite");
    expect(pageNumberChips(report({ page_numbers: custom }), "en", en).position?.text).toBe("Template: right");
  });

  it("mark the choices the template already follows, unless the rules are off", () => {
    const rowsOf = (numbers: api.PageNumbers) => toPageRows(numbers);
    const numbered = report({ page_numbers: { ...custom, format: "number" } });
    expect(pageNoEffect("enabled", rowsOf({ enabled: true }), true, numbered)).toBe(true);
    expect(pageNoEffect("enabled", rowsOf({ enabled: false }), true, numbered)).toBe(false);
    expect(pageNoEffect("enabled", rowsOf({ enabled: false }), true, report())).toBe(true);
    expect(pageNoEffect("format", rowsOf({ format: "number" }), true, numbered)).toBe(true);
    expect(pageNoEffect("position", rowsOf({ position: "left" }), true, numbered)).toBe(false);
    expect(pageNoEffect("enabled", rowsOf({ enabled: true }), false, numbered)).toBe(false);
    expect(pageNoEffect("format", rowsOf({ format: "number" }), true, null)).toBe(false);
    // As the template, a template without a number keeps none: format and position do nothing.
    expect(pageNoEffect("format", rowsOf({ format: "number" }), true, report())).toBe(true);
    expect(pageNoEffect("position", rowsOf({ position: "left" }), true, report())).toBe(true);
    expect(pageNoEffect("position", rowsOf({ enabled: true, position: "left" }), true, report())).toBe(false);
  });

  it("tell a number that shares its line", () => {
    expect(pageShared(report({ page_numbers: { ...custom, alone: false } }))).toBe(true);
    expect(pageShared(report({ page_numbers: custom }))).toBe(false);
    expect(pageShared(report())).toBe(false);
  });
});
