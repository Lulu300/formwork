import { describe, expect, it } from "vitest";

import type { ProfileFamily, Variant } from "./api/profile";
import {
  familyParts,
  filterByParts,
  languageParts,
  partsMatch,
  themeBase,
  variantParts,
  wordLanguages,
} from "./parts";

const word: Variant = { template: "templates/fr.docx", body: null, fields: {}, options: {} };
const themeOnly: Variant = { body: null, fields: {}, options: {} };

function family(id: string, variants: Record<string, Variant>, theme?: ProfileFamily["theme"]): ProfileFamily {
  return { id, name: id, default_lang: Object.keys(variants)[0], variants, theme };
}

const wordOnly = family("acme-memo", { fr: word });
const both = family("acme-report", { fr: word, es: themeOnly }, { base: "report" });
const notes = family("orbis-notes", { en: themeOnly }, {});
const builtIn = family("default", { en: word });

describe("parts (V4-D12)", () => {
  it("come from the Word templates and the theme of a profile", () => {
    expect(familyParts(wordOnly)).toBe("word");
    expect(familyParts(both)).toBe("word+theme");
    expect(familyParts(notes)).toBe("theme");
  });

  it("list the languages with a Word template, none for a theme-only profile", () => {
    expect(wordLanguages(both)).toEqual(["fr"]);
    expect(wordLanguages(notes)).toEqual([]);
  });

  it("of a language: a language without a Word template has the theme only", () => {
    expect(variantParts(both, "fr")).toBe("word+theme");
    expect(variantParts(both, "es")).toBe("theme");
    expect(variantParts(wordOnly, "fr")).toBe("word");
  });

  it("of a conversion: a language the profile lacks takes its default language's, as the conversion does", () => {
    expect(languageParts(both, "es")).toBe("theme");
    expect(languageParts(both, "de")).toBe("word+theme");
    expect(languageParts(family("acme-es", { es: themeOnly, fr: word }, {}), "de")).toBe("theme");
    // No language: the document's decides, so whatever any language makes.
    expect(languageParts(both, null)).toBe("word+theme");
    expect(languageParts(both, "")).toBe("word+theme");
  });

  it("filter the lists, keeping the built-in default and the profiles asked for", () => {
    const all = [builtIn, wordOnly, both, notes];
    expect(filterByParts(all, "all")).toEqual(all);
    expect(filterByParts(all, "word")).toEqual([builtIn, wordOnly, both]);
    expect(filterByParts(all, "theme")).toEqual([builtIn, both, notes]);
    expect(filterByParts(all, "theme", ["acme-memo"])).toEqual(all);
    expect(partsMatch("word+theme", "word") && partsMatch("word+theme", "theme")).toBe(true);
  });

  it("name the built-in theme a theme part starts from, paper by default", () => {
    expect(themeBase(both)).toBe("report");
    expect(themeBase(notes)).toBe("paper");
  });
});
