import { describe, expect, it } from "vitest";

import type * as api from "$lib/api";
import { familyParts, languageCards, partsMatch } from "$lib/parts";
import {
  clearedTexts,
  fontOptions,
  ownTexts,
  pruned,
  relinkTypography,
  resetTexts,
  setText,
  swatches,
  textOf,
  themeChanges,
  typographyDifferences,
  typographyLinked,
  unlinkTypography,
} from "./theme";

/** A profile with a French and an English variant and a theme. Acme is made up. */
function acme(): api.ProfileFamily {
  const variant = (template?: string): api.Variant => ({ template, body: null, fields: {}, options: {} });
  return {
    id: "acme",
    name: "Acme report",
    default_lang: "fr",
    theme: { base: "report", footer: "{organization}" },
    variants: { fr: variant("templates/fr.docx"), en: variant("templates/en.docx") },
  };
}

describe("what a profile produces", () => {
  it("comes from its templates and its theme", () => {
    const both = acme();
    expect(familyParts(both)).toBe("word+theme");
    const word = { ...acme(), theme: undefined };
    expect(familyParts(word)).toBe("word");
    const theme = acme();
    for (const variant of Object.values(theme.variants)) delete variant.template;
    expect(familyParts(theme)).toBe("theme");
  });

  it("filters the lists, a profile with both parts in each", () => {
    const word = { ...acme(), theme: undefined };
    expect(partsMatch(familyParts(acme()), "word")).toBe(true);
    expect(partsMatch(familyParts(acme()), "theme")).toBe(true);
    expect(partsMatch(familyParts(word), "theme")).toBe(false);
    expect(partsMatch(familyParts(word), "all")).toBe(true);
  });
});

describe("the language cards of Général", () => {
  const cards = (family: api.ProfileFamily, newWord = false) =>
    languageCards(family, newWord).map((card) => `${card.lang}:${card.parts}`);

  it("show a WORD line per language and a THÈME line with a theme", () => {
    expect(cards(acme())).toEqual(["fr:word+theme", "en:word+theme"]);
    expect(cards({ ...acme(), theme: undefined })).toEqual(["fr:word", "en:word"]);
    const themeOnly = acme();
    for (const variant of Object.values(themeOnly.variants)) delete variant.template;
    expect(cards(themeOnly)).toEqual(["fr:theme", "en:theme"]);
  });

  it("give a language without a template only its theme, and a new Word profile its template", () => {
    const mixed = acme();
    delete mixed.variants.en.template;
    expect(cards(mixed)).toEqual(["fr:word+theme", "en:theme"]);
    const chosen = { ...acme(), theme: undefined, variants: { fr: { body: null, fields: {}, options: {} } } };
    expect(cards(chosen, true)).toEqual(["fr:word"]);
  });

  it("are none for an empty profile, which shows the start area", () => {
    expect(cards({ id: "", name: "", default_lang: "", variants: {} })).toEqual([]);
  });
});

describe("the Word and theme typography of a language", () => {
  const defaults: api.Typography = { space_before: "thin", quotes: "french", apostrophe: true };

  it("are linked by default, with nothing stored for the theme", () => {
    const family = acme();
    expect(typographyLinked(family.variants.fr)).toBe(true);
    expect(typographyDifferences(family.variants.fr, defaults)).toEqual([]);
  });

  it("unlink into a copy of the Word rules, then differ where the theme is edited", () => {
    const fr = acme().variants.fr;
    fr.typography = { quotes: "keep" };
    fr.theme = { header: "{title}" };
    unlinkTypography(fr);
    expect(typographyLinked(fr)).toBe(false);
    expect(fr.theme).toEqual({ header: "{title}", typography: { quotes: "keep" } });
    // A copy: editing Word leaves the theme's rules alone.
    fr.typography.quotes = "english";
    expect(fr.theme.typography).toEqual({ quotes: "keep" });
    fr.theme.typography = { quotes: "keep", space_before: "nbsp" };
    expect(typographyDifferences(fr, defaults)).toEqual([
      { rule: "space_before", word: "thin", theme: "nbsp" },
      { rule: "quotes", word: "english", theme: "keep" },
    ]);
  });

  it("stay unlinked with an empty record, which follows the language defaults", () => {
    const en = acme().variants.en;
    unlinkTypography(en);
    expect(en.theme).toEqual({ typography: {} });
    expect(typographyLinked(en)).toBe(false);
    expect(typographyDifferences(en, defaults)).toEqual([]);
  });

  it("relink by dropping the theme's rules, and its override once it sets nothing else", () => {
    const fr = acme().variants.fr;
    fr.theme = { footer: "Acme", typography: { quotes: "keep" } };
    relinkTypography(fr);
    expect(fr.theme).toEqual({ footer: "Acme" });
    const en = acme().variants.en;
    en.theme = { typography: {} };
    relinkTypography(en);
    expect(en.theme).toBeUndefined();
    expect(typographyLinked(en)).toBe(true);
  });

  it("name the theme typography in the unsaved changes", () => {
    const edited = acme();
    unlinkTypography(edited.variants.en);
    expect(themeChanges(acme(), edited)).toEqual([{ kind: "themeTypography", lang: "en" }]);
  });
});

describe("header and footer texts", () => {
  it("edit the family's in the default language, and an override in another", () => {
    const family = acme();
    setText(family, "fr", "footer", "{organization} · Interne");
    expect(family.theme?.footer).toBe("{organization} · Interne");
    expect(family.variants.fr.theme).toBeUndefined();
    setText(family, "en", "footer", "{organization} · Internal");
    expect(family.variants.en.theme).toEqual({ footer: "{organization} · Internal" });
    expect(textOf(family, "en", "footer")).toBe("{organization} · Internal");
    // Back to the family's text, the override goes.
    setText(family, "en", "footer", "{organization} · Interne");
    expect(family.variants.en.theme).toBeUndefined();
  });

  it("reset to the family's, keeping the language's typography", () => {
    const family = acme();
    family.variants.en.theme = { header: "{title}", typography: {} };
    expect(ownTexts(family, "en")).toBe(true);
    resetTexts(family, "en");
    expect(family.variants.en.theme).toEqual({ typography: {} });
    expect(ownTexts(family, "en")).toBe(false);
    family.variants.fr.theme = { footer: "Interne" };
    resetTexts(family, "fr");
    expect(family.variants.fr.theme).toBeUndefined();
  });

  it("are cleared on save by an empty override", () => {
    const saved = acme();
    saved.variants.en.theme = { header: "Draft" };
    const edited = acme();
    clearedTexts(saved, edited);
    expect(edited.variants.en.theme).toEqual({});
    expect(edited.variants.fr.theme).toBeUndefined();
  });
});

describe("theme changes", () => {
  it("name the look and each language's texts", () => {
    const saved = acme();
    const edited = acme();
    edited.theme = { ...edited.theme, accent: "#7A1F3D" };
    edited.variants.en.theme = { header: "{title}" };
    expect(themeChanges(saved, edited)).toEqual([{ kind: "theme" }, { kind: "themeText", lang: "en" }]);
  });

  it("ignore records that set nothing", () => {
    const edited = acme();
    edited.theme = { ...edited.theme, fonts: {}, html: { fonts: undefined } };
    expect(pruned(edited.theme)).toEqual(acme().theme);
    expect(themeChanges(acme(), edited)).toEqual([]);
  });
});

describe("the look controls", () => {
  it("offer the base accent first, each colour once", () => {
    expect(swatches("#5E3A8C")[0]).toBe("#5E3A8C");
    expect(swatches("#5E3A8C").filter((colour) => colour.toLowerCase() === "#5E3A8C")).toHaveLength(1);
  });

  it("list the shipped fonts first, then this computer's, then one set elsewhere", () => {
    const options = fontOptions(["Inter", "Source Serif 4"], ["Arial", "Inter"], "Futura", "Formwork");
    expect(options.map((option) => option.value)).toEqual(["Inter", "Source Serif 4", "Arial", "Futura"]);
    expect(options[0].hint).toBe("Formwork");
    expect(options[2].hint).toBeUndefined();
  });
});
