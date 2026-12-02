import { describe, expect, it } from "vitest";

import type * as api from "$lib/api";
import { familyParts, partsMatch } from "$lib/parts";
import { clearedTexts, fontOptions, pruned, setText, swatches, textOf, themeChanges } from "./theme";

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
