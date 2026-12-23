import { render } from "svelte/server";
import { describe, expect, it, vi } from "vitest";

import type * as api from "#lib/api/profile.ts";
import { familyParts, languageCards, partsMatch } from "#lib/parts.ts";
import {
  changedWords,
  clearedTexts,
  copyTexts,
  fontList,
  fontOptions,
  inherits,
  ownTexts,
  pruned,
  relinkTypography,
  resetTexts,
  resetWord,
  setText,
  setWords,
  swatches,
  textOf,
  textPlaceholder,
  themeChanges,
  themeLine,
  typographyDifferences,
  typographyLinked,
  unlinkTypography,
  withoutTexts,
} from "./theme";
import { builtInTexts, builtInWords, hasBuiltInWords } from "./theme-catalog.svelte";
import ThemeWordsDialog from "./ThemeWordsDialog.svelte";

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
    expect(swatches("#5e3a8c")[0]).toBe("#5e3a8c");
    expect(swatches("#5e3a8c").filter((colour) => colour.toLowerCase() === "#5e3a8c")).toHaveLength(1);
  });

  it("list the shipped fonts first, then this computer's, then one set elsewhere", () => {
    const list = fontList(["Inter", "Source Serif 4"], ["Arial", "Inter"], "Formwork");
    const options = fontOptions(list, "Futura");
    expect(options.map((option) => option.value)).toEqual(["Inter", "Source Serif 4", "Arial", "Futura"]);
    expect(options[0].hint).toBe("Formwork");
    expect(options[2].hint).toBeUndefined();
    // A listed family shares the one array, so three menus build nothing again.
    expect(fontOptions(list, "Arial")).toBe(list.options);
    expect(list.options).toHaveLength(3);
  });
});

describe("the five texts of a language", () => {
  it("are inherited from the default language until the language sets one", () => {
    const family = acme();
    family.theme = { ...family.theme, notice: "INTERNAL" };
    expect(inherits(family, "en", "notice")).toBe(true);
    expect(inherits(family, "fr", "notice")).toBe(false);
    expect(inherits(family, "en", "closing")).toBe(false);
    setText(family, "en", "notice", "PRIVATE");
    expect(inherits(family, "en", "notice")).toBe(false);
    expect(textOf(family, "en", "notice")).toBe("PRIVATE");
  });

  it("show an inherited text as the placeholder of the empty field, a cleared one as empty on purpose", () => {
    const family = acme();
    family.theme = { ...family.theme, header: "{title}", closing: "Questions? Ask us." };
    expect(textPlaceholder(family, "en", "header")).toBe("As FR: {title}");
    expect(textPlaceholder(family, "fr", "header")).toBe("e.g. {title}");
    setText(family, "en", "closing", "");
    expect(textPlaceholder(family, "en", "closing")).toBe("Nothing in this language");
  });

  it("store an empty string when an inherited text is cleared", () => {
    const family = acme();
    family.theme = { ...family.theme, closing: "Questions? Ask us." };
    setText(family, "en", "closing", "");
    expect(family.variants.en.theme).toEqual({ closing: "" });
    expect(inherits(family, "en", "closing")).toBe(false);
    expect(textOf(family, "en", "closing")).toBe("");
  });

  it("copy from the default language as the language's own, to translate", () => {
    const family = acme();
    family.theme = { ...family.theme, header: "{title}", notice: "INTERNAL" };
    family.variants.en.theme = { notice: "PRIVATE", typography: {} };
    copyTexts(family, "en");
    expect(family.variants.en.theme).toEqual({ header: "{title}", footer: "{organization}", notice: "INTERNAL", typography: {} });
    const before = structuredClone(family.variants.fr);
    copyTexts(family, "fr");
    expect(family.variants.fr).toEqual(before);
  });

  it("are dropped, with the words, from a language added as a copy", () => {
    expect(withoutTexts({ header: "A", words: { contents: "X" }, typography: {}, pdf: "default" })).toEqual({
      typography: {},
      pdf: "default",
    });
    expect(withoutTexts({ footer: "A" })).toBeUndefined();
  });
});

describe("the theme words of a language", () => {
  it("store only the changed ones, and drop a word back at the built-in one", () => {
    const family = acme();
    const builtIn = { contents: "Table des matières", page: "Page" };
    setWords(family, "fr", { contents: "Sommaire", page: "Page", date: "" }, builtIn);
    expect(family.variants.fr.theme).toEqual({ words: { contents: "Sommaire" } });
    setWords(family, "fr", {}, builtIn);
    expect(family.variants.fr.theme).toBeUndefined();
  });

  it("keep the language's other settings", () => {
    const family = acme();
    family.variants.fr.theme = { footer: "Interne", words: { contents: "Sommaire" } };
    setWords(family, "fr", { page: "Feuillet" }, {});
    expect(family.variants.fr.theme).toEqual({ footer: "Interne", words: { page: "Feuillet" } });
  });

  it("reset one word of the draft, and count the changed ones", () => {
    const draft = { contents: "Sommaire", page: "Page", memo: "" };
    expect(resetWord(draft, "contents")).toEqual({ page: "Page", memo: "" });
    expect(changedWords(draft, { page: "Page" })).toBe(1);
  });

  it("are listed in the unsaved changes", () => {
    const edited = acme();
    edited.variants.fr.theme = { words: { contents: "Sommaire" } };
    expect(themeChanges(acme(), edited)).toEqual([{ kind: "themeWords", lang: "fr" }]);
  });
});

describe("the theme line of a language card", () => {
  it("counts the texts the language sets and those it takes from the default", () => {
    const family = acme();
    family.theme = { ...family.theme, header: "{title}", notice: "INTERNAL", closing: "Thanks" };
    expect(themeLine(family, "fr", true)).toBe("Texts: 4/5 · Words: built in");
    family.variants.en.theme = { footer: "Internal", words: { contents: "Table of contents", page: "Sheet" } };
    expect(themeLine(family, "en", true)).toBe("Texts: 1/5, 3 as FR · Words: built in, 2 changed");
  });

  it("says English with SMP-19 for a language without built-in words (SMP-19)", () => {
    builtInWords.set("pl", [{ key: "contents", text: "Contents", source: "english" }]);
    builtInWords.set("en", [{ key: "contents", text: "Contents", source: "built-in" }]);
    expect(hasBuiltInWords("pl")).toBe(false);
    expect(hasBuiltInWords("en")).toBe(true);
    expect(builtInTexts("pl")).toEqual({});
    expect(builtInTexts("en")).toEqual({ contents: "Contents" });
    expect(themeLine(acme(), "pl", hasBuiltInWords("pl"))).toContain("Words: English (SMP-19)");
  });
});

describe("the theme words window", () => {
  // Language names follow the language of the page.
  vi.stubGlobal("document", { documentElement: { lang: "en" } });

  /** The window on `lang`, the profile changing `words` in each language. */
  function window(lang: string, words: Record<string, Record<string, string>>): string {
    const props = { name: "Acme report", languages: ["fr", "pl"], lang, words, onapply: () => {}, onclose: () => {} };
    return render(ThemeWordsDialog, { props }).body;
  }

  it("shows each word under its plain label, the built-in word as placeholder and a reset for a changed one", () => {
    builtInWords.set("fr", [
      { key: "contents", text: "Sommaire", source: "built-in" },
      { key: "page", text: "Page", source: "built-in" },
      { key: "of", text: "sur", source: "built-in" },
    ]);
    const body = window("fr", { fr: { page: "Feuille" } });
    expect(body).toContain("Theme words");
    expect(body).toContain("Acme report");
    expect(body).toContain("Contents title");
    expect(body).toContain('placeholder="Sommaire"');
    expect(body).toContain('value="Feuille"');
    expect(body.match(/aria-label="Back to the default word"/g)).toHaveLength(1);
    expect(body).toContain("1 word changed");
    expect(body).toContain("example: “Feuille 3 sur 12”");
    expect(body).not.toContain("No default words");
  });

  it("warns that a language without built-in words writes English (SMP-19)", () => {
    builtInWords.set("pl", [{ key: "contents", text: "Contents", source: "english" }]);
    const body = window("pl", {});
    expect(body).toContain("No default words in Polish.");
    expect(body).toContain("SMP-19");
    expect(body).not.toContain("Back to the default word");
  });
});
