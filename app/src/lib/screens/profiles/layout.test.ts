import { describe, expect, it } from "vitest";

import type * as api from "$lib/api";
import { type Language, type MessageKey, translate } from "$lib/i18n";
import {
  captionSample,
  chips47,
  cmLength,
  coverReached,
  formatSample,
  imageWidths,
  lengthCm,
  prefilledPadding,
  shownCm,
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
    image_align: { value: null, sources: [] },
    cell_padding: { value: null, sources: [] },
    table_borders: unset,
    first_line_indent: { value: null, sources: [] },
    line_spacing: { value: null, sources: [] },
    justify: unset,
    heading_numbering: unset,
    caption_style: true,
    ...changes,
  };
}

/** A report whose template breaks before `heading 1` only. */
const breaksBeforeH1 = () =>
  report({ page_break_before: [on("heading 1"), unset, unset, unset, unset, unset] });

const rows = (changes: Partial<LayoutRows>): LayoutRows => ({ ...toRows(undefined), ...changes });

describe("layout rows", () => {
  it("show unset rules as the template", () => {
    expect(toRows(undefined)).toEqual({
      enabled: true,
      tableWidth: "template",
      splitRows: "template",
      pageBreaks: "template",
      levels: [],
      breaksAfter: false,
      afterLevels: [],
      keepWithNext: "template",
      widowControl: "template",
      tocLevels: null,
      cellPadding: { horizontal: null, vertical: null },
      borders: null,
      imageWidth: null,
      imageAlign: null,
      captions: false,
      indent: null,
      justify: "template",
      lineSpacing: null,
      numbering: "template",
      alignNumbers: false,
      keepWithIntro: false,
    });
    expect(toLayout(toRows(undefined))).toBeUndefined();
    // An unset width is "as the template"; a stored one keeps its meaning.
    expect(toRows({}).tableWidth).toBe("template");
    expect(toRows({ tables: { width: "content" } }).tableWidth).toBe("content");
    expect(toLayout(toRows({ tables: { width: "content" } }))).toEqual({ tables: { width: "content" } });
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
    expect(layoutChanges(saved, family({ fr: variant(), en: variant(undefined, { toc_update_on_open: true }) }))).toEqual([
      { kind: "layout", lang: "en" },
    ]);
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
    expect(styleName("Table Grid", "fr")).toBe("Grille du tableau");
    expect(styleName("Table Grid", "en")).toBe("Table Grid");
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
      text: "Tableaux du modèle : ajustés au contenu",
      on: false,
    });
    expect(tableChip("width", tables(off(), unset), fr).text).toBe("Tableaux du modèle : pleine largeur");
    expect(tableChip("split", tables(off(), off()), en).text).toBe("Template tables: rows never split");
    expect(tableChip("split", tables(on(), { state: "mixed", sources: [] }), en).text).toBe(
      "Template tables: both",
    );
    // Sample tables whose rows set nothing, and no sample table at all, read apart.
    expect(tableChip("split", tables(on(), unset), fr).text).toBe("Le modèle ne précise rien");
    expect(tableChip("width", report(), fr).text).toBe("Pas de tableau d’exemple dans le modèle");
    expect(tableChip("split", report(), fr).text).toBe("Pas de tableau d’exemple dans le modèle");
    // A table style that keeps rows whole speaks even without a width (LAY-09).
    expect(tableChip("split", tables(unset, off()), fr).text).toBe("Tableaux du modèle : lignes jamais coupées");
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

describe("4.7 rules", () => {
  it("read back what they write, a padding pair and a length in another unit as stored", () => {
    const full: api.Layout = {
      tables: { cell_padding: { horizontal: "6pt" }, borders: "horizontal" },
      images: { max_width: 80, align: "center", captions: true },
      body: { first_line_indent: "0.5in", justify: false, line_spacing: 1.15 },
      headings: { numbering: true },
    };
    expect(toLayout(toRows(full))).toEqual(full);
    expect(toRows(full)).toMatchObject({ cellPadding: { horizontal: "6pt", vertical: null }, justify: "off" });
    // Captions have two states: off writes nothing (LAY-19).
    expect(toLayout(rows({ captions: false }))).toBeUndefined();
    expect(toLayout(toRows({ images: { captions: false } }))).toBeUndefined();
    expect(toLayout(rows({ numbering: "off" }))).toEqual({ headings: { numbering: false } });
  });

  it("write the 4.12 rules, off as nothing (LAY-20, LAY-21)", () => {
    const full: api.Layout = { tables: { align_numbers: true }, lists: { keep_with_intro: true } };
    expect(toRows(full)).toMatchObject({ alignNumbers: true, keepWithIntro: true });
    expect(toLayout(toRows(full))).toEqual(full);
    expect(toLayout(rows({ alignNumbers: true }))).toEqual({ tables: { align_numbers: true } });
    expect(toLayout(rows({ keepWithIntro: true }))).toEqual({ lists: { keep_with_intro: true } });
    expect(toLayout(toRows({ tables: { align_numbers: false }, lists: { keep_with_intro: false } }))).toBeUndefined();
  });

  it("show lengths in centimetres with the decimal sign of the UI, stored in cm once changed", () => {
    expect(lengthCm("1.25cm")).toBe(1.25);
    expect(lengthCm("6pt")).toBe(0.21);
    expect(lengthCm("0.5in")).toBe(1.27);
    expect(lengthCm("12mm")).toBe(1.2);
    expect(lengthCm("0")).toBe(0);
    expect(lengthCm("-0.63cm")).toBe(-0.63);
    expect(lengthCm("2")).toBeNull();
    expect(lengthCm("1,5cm")).toBeNull();
    expect(cmLength(1.5)).toBe("1.5cm");
    expect(cmLength(0.2 + 0.1)).toBe("0.3cm");
    expect(shownCm(1.25, "fr")).toBe("1,25 cm");
    expect(shownCm(1.25, "en")).toBe("1.25 cm");
  });

  it("say what the template does for each, the table rules as hints", () => {
    const template = report({
      cell_padding: { value: { horizontal: "0.19cm", vertical: "0cm" }, sources: [style("Table Grid")] },
      table_borders: on("Table Grid"),
      image_align: { value: "both", sources: [style("Normal")] },
      first_line_indent: { value: "-0.63cm", sources: [style("Normal")] },
      line_spacing: { value: "exact 12pt", sources: [] },
      heading_numbering: on("heading 1"),
    });
    const chips = chips47(template, "fr", fr);
    expect(chips.padding).toEqual({ text: "Modèle : côtés 0,19 cm, haut et bas 0 cm · style Grille du tableau", on: false });
    expect(chips.borders).toEqual({ text: "Le style de tableau dessine déjà des bordures · style Grille du tableau", on: true });
    expect(chips.imageAlign.text).toBe("Modèle : justifiée · style Normal");
    expect(chips.imageWidth.text).toBe("Modèle : 100 % de la largeur du texte");
    expect(chips.indent.text).toBe("Modèle : retrait négatif de 0,63 cm · style Normal");
    expect(chips.lineSpacing.text).toBe("Modèle : exactement 12 pt");
    expect(chips.numbering.text).toBe("Le modèle numérote ses titres · style Titre 1");
    const plain = chips47(report(), "en", en);
    expect(plain.indent.text).toBe("The template does not say");
    expect(plain.borders).toEqual({ text: "The table style draws no border", on: false });
    expect(plain.numbering.text).toBe("The template does not number its headings");
    expect(chips47(report({ line_spacing: { value: "1.15", sources: [] } }), "fr", fr).lineSpacing.text).toBe("Modèle : 1,15");
  });

  it("mark the choices the template already follows", () => {
    const template = report({
      image_align: { value: "center", sources: [] },
      first_line_indent: { value: "1.25cm", sources: [] },
      line_spacing: { value: "1.15", sources: [] },
      justify: on("Normal"),
    });
    expect(noEffect("imageWidth", rows({ imageWidth: 100 }), template)).toBe(true);
    expect(noEffect("imageWidth", rows({ imageWidth: 80 }), template)).toBe(false);
    expect(noEffect("imageAlign", rows({ imageAlign: "center" }), template)).toBe(true);
    expect(noEffect("indent", rows({ indent: "12.5mm" }), template)).toBe(true);
    expect(noEffect("indent", rows({ indent: "1cm" }), template)).toBe(false);
    expect(noEffect("lineSpacing", rows({ lineSpacing: 1.15 }), template)).toBe(true);
    expect(noEffect("justify", rows({ justify: "on" }), template)).toBe(true);
    // Without numbered headings, "No" removes nothing (LAY-18); "Yes" adds numbers.
    expect(noEffect("numbering", rows({ numbering: "off" }), report())).toBe(true);
    expect(noEffect("numbering", rows({ numbering: "on" }), report())).toBe(false);
    expect(noEffect("numbering", rows({ numbering: "on" }), report({ heading_numbering: on("heading 1") }))).toBe(true);
    expect(noEffect("imageWidth", rows({ enabled: false, imageWidth: 100 }), template)).toBe(false);
  });

  it("start Custom from the table style's padding, else Word's", () => {
    const template = report({ cell_padding: { value: { horizontal: "0.1cm", vertical: "0.05cm" }, sources: [] } });
    expect(prefilledPadding(template)).toEqual({ horizontal: "0.1cm", vertical: "0.05cm" });
    expect(prefilledPadding(null)).toEqual({ horizontal: "0.19cm", vertical: "0cm" });
  });

  it("offer the picture widths from the widest, with a stored one not listed", () => {
    expect(imageWidths(null)[0]).toBe(100);
    expect(imageWidths(85)).toContain(85);
    expect(imageWidths(85).indexOf(85)).toBe(imageWidths(85).indexOf(90) + 1);
  });

  it("lay_19 shows a caption in the variant language", () => {
    expect(captionSample("fr")).toBe("Figure 1\u00a0: Titre de l’image");
    expect(captionSample("de-DE")).toBe("Abbildung 1: Bildtitel");
    expect(captionSample("ja")).toBe("Figure 1: Image title");
  });
});

describe("as the template on the rows no template carries", () => {
  it("stores the unset state and reads it back, and an old layout loads unchanged", () => {
    const set = rows({ breaksAfter: true, afterLevels: [1], captions: true, alignNumbers: true, keepWithIntro: true });
    const back = set && toLayout(set);
    expect(toRows(back)).toMatchObject({ breaksAfter: true, captions: true, alignNumbers: true, keepWithIntro: true });
    const unset = rows({ breaksAfter: false, captions: false, alignNumbers: false, keepWithIntro: false });
    expect(toLayout(unset)).toBeUndefined();
    const old = { headings: { page_break_after: [2] }, images: { captions: true }, tables: { align_numbers: true } };
    expect(toLayout(toRows(old))).toEqual(old);
  });
});
