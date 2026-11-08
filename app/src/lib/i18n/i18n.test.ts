import { describe, expect, it } from "vitest";

import { messages, pickLanguage, translate } from "./index";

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
    expect(translate("en", "output.planned", { name: "a.pdf" })).toBe("a.pdf, in {folder}.");
  });

  it("has the same strings in every language", () => {
    const keys = Object.keys(messages.en).sort();
    expect(Object.keys(messages.fr).sort()).toEqual(keys);
    for (const text of Object.values(messages.fr)) expect(text.trim()).not.toBe("");
  });
});
