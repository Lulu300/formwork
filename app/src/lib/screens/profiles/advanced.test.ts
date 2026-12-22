import { describe, expect, it } from "vitest";

import type { ProfileFamily, Typography, Variant } from "$lib/api/profile";
import type { StyleKind, TemplateStyle } from "$lib/api/templates";
import {
  advancedChanges,
  ADVANCED_OPTIONS,
  CODE_THEMES,
  setColumn,
  setOption,
  setStyle,
  setTable,
  STYLE_ROLES,
  styleNames,
} from "./advanced";
import { setThemePdf, themeChanges, withTypographyEnabled } from "./theme";

/** A variant with a version table of three columns. Synthetic. */
function variant(): Variant {
  return {
    template: "templates/fr.docx",
    body: { start: "marker" },
    fields: {},
    options: {},
    version_table: { header: ["Version", "Date", "Suivi"], columns: ["version", "date", "changes"], order: "oldest-first" },
  };
}

const family = (v: Variant): ProfileFamily => ({ id: "acme", name: "Acme", default_lang: "fr", variants: { fr: v } });

describe("options of the Advanced tab (WP-188 item 1)", () => {
  it("writes a value and removes the key when it is unset, so nothing stays written", () => {
    const v = variant();
    setOption(v, "first_h1", "keep");
    setOption(v, "author_separator", " ; ");
    expect(v.options).toEqual({ first_h1: "keep", author_separator: " ; " });
    setOption(v, "first_h1", undefined);
    setOption(v, "author_separator", "");
    setOption(v, "code_theme", "  ");
    expect(v.options).toEqual({});
  });

  it("writes a separator of spaces, since a single space is a value (WP-188 note)", () => {
    const v = variant();
    setOption(v, "author_separator", " ");
    expect(v.options).toEqual({ author_separator: " " });
    setOption(v, "author_separator", "");
    expect(v.options).toEqual({});
  });

  it("keeps a boolean false, which is a choice, and drops only an unset value", () => {
    const v = variant();
    setOption(v, "strip_heading_numbers", false);
    setOption(v, "styles_from_samples", false);
    expect(v.options).toEqual({ strip_heading_numbers: false, styles_from_samples: false });
  });

  it("lists the shipped code themes, the default first", () => {
    expect(CODE_THEMES[0]).toBe("InspiredGitHub");
    expect(ADVANCED_OPTIONS).toContain("pdf_engine");
  });
});

describe("version table (WP-188 item 3)", () => {
  it("trades two columns when a key is already shown, since each key has one column", () => {
    const v = variant();
    setColumn(v, 0, "changes");
    expect(v.version_table?.columns).toEqual(["changes", "date", "version"]);
    setColumn(v, 1, "author");
    expect(v.version_table?.columns).toEqual(["changes", "author", "version"]);
  });

  it("sets the date format and the order, and unsets an empty format", () => {
    const v = variant();
    setTable(v, { date_format: "MM/yy", order: "newest-first" });
    expect(v.version_table).toMatchObject({ date_format: "MM/yy", order: "newest-first" });
    setTable(v, { date_format: undefined });
    expect(v.version_table).not.toHaveProperty("date_format");
  });

  it("never invents a table for a template without one", () => {
    const v = { ...variant(), version_table: undefined };
    setTable(v, { order: "newest-first" });
    setColumn(v, 0, "date");
    expect(v.version_table).toBeUndefined();
  });
});

describe("styles (WP-188 item 4)", () => {
  it("names a role and removes it, then `styles` itself once empty", () => {
    const v = variant();
    setStyle(v, "code_block", " Code Block 2 ");
    expect(v.styles).toEqual({ code_block: "Code Block 2" });
    setStyle(v, "code_block", "");
    expect(v.styles).toBeUndefined();
  });

  it("offers the template styles of the role's kind, each name once", () => {
    const style = (name: string, kind: StyleKind, id = name): TemplateStyle => ({ id, name, kind, built_in: true });
    const styles = [
      style("Heading 1", "paragraph"),
      style("Hyperlink", "character"),
      style("Table Grid", "table"),
      style("Heading 1", "paragraph", "Heading1b"),
      style("Strong", "character"),
    ];
    expect(styleNames(styles, "paragraph")).toEqual(["Heading 1"]);
    expect(styleNames(styles, "character")).toEqual(["Hyperlink", "Strong"]);
    expect(styleNames(styles, "table")).toEqual(["Table Grid"]);
    const kinds = Object.fromEntries(STYLE_ROLES.map((row) => [row.role, row.kind]));
    expect([kinds.table, kinds.hyperlink, kinds.code_char, kinds.code_block]).toEqual(["table", "character", "character", "paragraph"]);
  });

  it("lists every role once, each with a default name", () => {
    expect(new Set(STYLE_ROLES.map((row) => row.role)).size).toBe(22);
    expect(STYLE_ROLES.every((row) => row.fallback !== "")).toBe(true);
  });
});

describe("changes of a variant", () => {
  it("names the variant whose options, table or styles differ, and only then", () => {
    const saved = family(variant());
    const edited = family(variant());
    expect(advancedChanges(saved, edited)).toEqual([]);
    setOption(edited.variants.fr, "code_theme", "Solarized (dark)");
    expect(advancedChanges(saved, edited)).toEqual([{ kind: "advanced", lang: "fr" }]);
    const removed = family(variant());
    delete removed.variants.fr.version_table;
    expect(advancedChanges(saved, removed)).toEqual([{ kind: "advanced", lang: "fr" }]);
  });
});

describe("theme PDF default (WP-188 item 2)", () => {
  it("sets `pdf: default` next to the other theme texts and removes it with no trace", () => {
    const edited = family(variant());
    setThemePdf(edited, "fr", true);
    expect(edited.variants.fr.theme).toEqual({ pdf: "default" });
    expect(themeChanges(family(variant()), edited)).toEqual([{ kind: "themePdf", lang: "fr" }]);
    edited.variants.fr.theme = { pdf: "default", footer: "x" };
    setThemePdf(edited, "fr", false);
    expect(edited.variants.fr.theme).toEqual({ footer: "x" });
    edited.variants.fr.theme = { pdf: "default" };
    setThemePdf(edited, "fr", false);
    expect(edited.variants.fr.theme).toBeUndefined();
  });
});

describe("typography switch (WP-188 item 5)", () => {
  it("turns every rule off without touching them, and back on by removing the key", () => {
    const rules: Typography = { quotes: "english", hyphenation: true };
    const off = withTypographyEnabled(rules, false);
    expect(off).toEqual({ quotes: "english", hyphenation: true, enabled: false });
    expect(withTypographyEnabled(off, true)).toEqual(rules);
  });
});
