import { describe, expect, it } from "vitest";

import { type MessageKey, elide, messages, pickLanguage, translate } from "./index";

describe("pickLanguage", () => {
  it("picks French for any French locale", () => {
    expect(pickLanguage("fr")).toBe("fr");
    expect(pickLanguage("fr-FR")).toBe("fr");
    expect(pickLanguage("FR_ca.UTF-8")).toBe("fr");
  });

  it("picks English for English, other languages and an unknown locale", () => {
    expect(pickLanguage("en-GB")).toBe("en");
    expect(pickLanguage("de-DE")).toBe("en");
    expect(pickLanguage("")).toBe("en");
    expect(pickLanguage("frisian")).toBe("en");
  });
});

describe("translate", () => {
  it("fills placeholders and keeps unknown ones", () => {
    expect(translate("fr", "warnings.heading", { count: 2 })).toBe("Avertissements (2)");
    expect(translate("en", "work.filled", { filled: 4 })).toBe("4 of {count} filled");
  });

  it("has the same strings in every language", () => {
    const keys = Object.keys(messages.en).sort();
    expect(Object.keys(messages.fr).sort()).toEqual(keys);
    for (const text of Object.values(messages.fr)) expect(text.trim()).not.toBe("");
  });
});

describe("elide", () => {
  it("elides de and le before a vowel in French", () => {
    expect(elide("fr", "Seuls les profils de ", "Acme")).toBe("Seuls les profils d’");
    expect(elide("fr", "Que faire de ", "Été 2026")).toBe("Que faire d’");
    expect(elide("fr", "le ", "outil")).toBe("l’");
    expect(elide("fr", "De ", "Acme")).toBe("D’");
    expect(elide("fr", "« de ", "Yvelines")).toBe("« d’");
  });

  it("elides before a mute h, not an aspirated one", () => {
    expect(elide("fr", "les profils de ", "Hôpital Nord")).toBe("les profils d’");
    expect(elide("fr", "les profils de ", "Habitat 76")).toBe("les profils d’");
    expect(elide("fr", "les profils de ", "Hachette")).toBe("les profils de ");
  });

  it("keeps de before a consonant, a digit, a y before a vowel, and other words", () => {
    expect(elide("fr", "les profils de ", "Ville de Lyon")).toBe("les profils de ");
    expect(elide("fr", "Converti le ", "18 novembre")).toBe("Converti le ");
    expect(elide("fr", "les profils de ", "Yaourt SA")).toBe("les profils de ");
    expect(elide("fr", "la variante ", "EN")).toBe("la variante ");
    expect(elide("fr", "garde ", "Acme")).toBe("garde ");
  });

  it("changes nothing in English", () => {
    expect(elide("en", "Copy of de ", "Acme")).toBe("Copy of de ");
  });

  it("applies when a French string fills a placeholder", () => {
    expect(translate("fr", "organization.banner", { name: "Acme" })).toBe(
      "Seuls les profils d’Acme sont affichés.",
    );
    expect(translate("fr", "organization.banner", { name: "Acme" })).toBe(
      "Seuls les profils d’Acme sont affichés.",
    );
    expect(translate("fr", "organization.banner", { name: "Ville de Lyon" })).toBe(
      "Seuls les profils de Ville de Lyon sont affichés.",
    );
    expect(translate("fr", "import.choiceFor", { name: "Acme FR" })).toBe("Que faire d’Acme FR");
    expect(translate("en", "organization.banner", { name: "Acme" })).toBe("Only the profiles of Acme are shown.");
  });
});

describe("unsaved changes summary", () => {
  it("leaves the punctuation of each line to the list, so the last one ends with a full stop", () => {
    const lines = ["name", "organization", "kind", "outputName", "defaultLang", "field", "fieldOf"]
      .concat(["fieldAdded", "fieldRemoved", "typography"])
      .map((name) => `changes.${name}` as MessageKey);
    for (const language of ["en", "fr"] as const) {
      for (const key of lines) expect(messages[language][key], key).not.toMatch(/[;.]$/);
    }
    expect(translate("fr", "changes.line", { change: "le nom" })).toBe("le nom ;");
    expect(translate("fr", "changes.lastLine", { change: "la typographie de la variante FR" })).toBe(
      "la typographie de la variante FR.",
    );
  });
});
