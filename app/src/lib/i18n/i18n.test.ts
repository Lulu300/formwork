import { describe, expect, it } from "vitest";

import { formatName } from "#lib/screens/home/home.ts";
import { isMessageKey, loadLanguage, t, uiLanguage } from "./current.svelte";
import { type Language, type MessageKey, elide, formatMessage, messages, pickLanguage, translate } from "./index";

// Record the names the translator looks up so the test uses its exact token syntax.
function placeholders(language: Language, text: string): Set<string> {
  const names = new Set<string>();
  const params = new Proxy({}, {
    has(target, name) {
      names.add(String(name));
      return Reflect.has(target, name);
    },
  });
  formatMessage(language, text, params);
  return names;
}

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

  it("counts each interpolated name once and ignores literal braces", () => {
    expect(placeholders("en", "{item_2} {count} {item_2} {not a token}")).toEqual(new Set(["count", "item_2"]));
  });

  it("has nonblank translations with matching keys and placeholders", () => {
    const keys = Object.keys(messages.en).sort() as MessageKey[];
    expect(Object.keys(messages.fr).sort(), "fr keys compared with en").toEqual(keys);
    for (const key of keys) {
      for (const language of ["en", "fr"] as const) {
        expect.soft(messages[language][key].trim(), `${language} ${key}`).not.toBe("");
      }
      const english = placeholders("en", messages.en[key]);
      const french = placeholders("fr", messages.fr[key]);
      expect.soft(french, `${key} placeholders (expected en, received fr)`).toEqual(english);
    }
  });
});

describe("elide", () => {
  it("elides de before a vowel in French", () => {
    expect(elide("fr", "Seuls les profils de ", "Orbis")).toBe("Seuls les profils d’");
    expect(elide("fr", "Que faire de ", "Été 2026")).toBe("Que faire d’");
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

  it("leaves le alone: French texts put it only before dates", () => {
    expect(elide("fr", "le ", "outil")).toBe("le ");
    expect(elide("fr", "Converti le ", "1er décembre")).toBe("Converti le ");
  });

  it("changes nothing in English", () => {
    expect(elide("en", "Copy of de ", "Acme")).toBe("Copy of de ");
  });

  it("applies when a French string fills a placeholder", () => {
    expect(translate("fr", "organization.banner", { name: "Orbis" })).toBe(
      "Seuls les profils d’Orbis sont affichés.",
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

  it("keeps every French date, number and phrase text right", () => {
    expect(translate("fr", "home.convertedOn", { date: "18/11/2026", time: "21:30" })).toBe(
      "Converti le 18/11/2026 à 21:30",
    );
    expect(translate("fr", "work.modifiedOn", { date: "08/11/2026", time: "09:05" })).toBe(
      "modifié le 08/11/2026 à 09:05",
    );
    const unknown = translate("fr", "import.modifiedUnknown");
    const known = translate("fr", "import.modifiedOn", { date: "10/11" });
    expect(translate("fr", "import.present", { theirs: known, yours: unknown })).toBe(
      "Existe déjà · importé modifié le 10/11, le vôtre modifié à une date inconnue",
    );
    const theirs = translate("en", "import.modifiedUnknown");
    const yours = translate("en", "import.modifiedOn", { date: "10/11" });
    expect(translate("en", "import.present", { theirs, yours })).toBe(
      "Already present · imported one modified on an unknown date, yours modified on 10/11",
    );
  });
});

describe("profile and file actions", () => {
  it("names the profile to delete by its name, as the dialog title does", () => {
    const templates = translate("fr", "delete.templatesOther", { count: 2 });
    expect(translate("fr", "delete.text", { name: "Note", templates, languages: "FR, EN" })).toBe(
      "Le profil « Note » et ses 2 modèles Word (FR, EN) sont retirés de Formwork. Les documents déjà convertis ne changent pas.",
    );
    expect(translate("en", "delete.textNoTemplate", { name: "Note" })).toMatch(/^The profile “Note” and its settings/);
  });

  it("offers Convert for a file never converted, Convert again after a conversion", () => {
    expect([translate("fr", "home.convert"), translate("fr", "home.reconvert")]).toEqual(["Convertir", "Reconvertir"]);
    expect([translate("en", "home.convert"), translate("en", "home.reconvert")]).toEqual(["Convert", "Convert again"]);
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

describe("lazy locale loading", () => {
  it("loads only the requested catalog and switches reactively", async () => {
    await loadLanguage("fr");
    expect(uiLanguage()).toBe("fr");
    expect(t("tabs.convert")).toBe(messages.fr["tabs.convert"]);
    expect(isMessageKey("field.title")).toBe(true);
    expect(isMessageKey("not.a.key")).toBe(false);

    await loadLanguage("en");
    expect(uiLanguage()).toBe("en");
    expect(t("tabs.convert")).toBe(messages.en["tabs.convert"]);
  });

  it("keeps home format labels aligned with the message catalogs", () => {
    for (const lang of ["en", "fr"] as const) {
      expect(formatName("html", lang)).toBe(messages[lang]["work.webPage"]);
      expect(formatName("pdf", lang, "theme")).toBe(`PDF (${messages[lang]["output.tagTheme"]})`);
      expect(formatName("pdf", lang, "word", true)).toBe(`PDF (${messages[lang]["output.tagWord"]})`);
    }
  });
});
