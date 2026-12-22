import { describe, expect, it } from "vitest";

import { changes, remarkedLanguages } from "./changes";
import { family } from "./fixtures";
import { isOn, setOn } from "./formats";

describe("unsaved changes", () => {
  const saved = family("acme", "Rapport", { output_name: "{title}" }, ["fr", "en"]);
  saved.variants.fr.fields = {
    date: { target: "text:JJ/MM/AAAA", format: "dd/MM/yyyy" },
    client: { label: "Client", target: "cc:Client" },
  };

  it("are none for the same profile", () => {
    expect(changes(saved, structuredClone(saved))).toEqual([]);
  });

  it("name the family data, each field and its parts, and the typography", () => {
    const edited = structuredClone(saved);
    edited.name = "Rapport technique";
    edited.organization = "Acme";
    edited.variants.en.options.clean_file_names = false;
    const fr = edited.variants.fr;
    fr.fields.date = { ...fr.fields.date, format: "d MMMM yyyy", default: { date: "file" } };
    delete fr.fields.client;
    fr.fields.ref = { target: "cc:Ref" };
    edited.variants.en.typography = { quotes: "german" };
    expect(changes(saved, edited)).toEqual([
      { kind: "name" },
      { kind: "organization" },
      { kind: "outputName" },
      { kind: "field", name: "date", lang: "fr", parts: ["format", "default"] },
      { kind: "fieldAdded", name: "ref", lang: "fr" },
      { kind: "fieldRemoved", name: "Client", lang: "fr" },
      { kind: "typography", lang: "en" },
    ]);
  });

  it.each(["math", "mermaid"] as const)("name the %s switch of a variant, which is on by default", (option) => {
    const edited = structuredClone(saved);
    expect(isOn(edited.variants.fr.options, option)).toBe(true);
    setOn(edited.variants.fr, option, false);
    expect(edited.variants.fr.options).toEqual({ [option]: false });
    expect(changes(saved, edited)).toEqual([{ kind: option, lang: "fr" }]);
    // Back on, the option goes: the profile is as saved.
    setOn(edited.variants.fr, option, true);
    expect(edited.variants.fr.options).toEqual({});
    expect(changes(saved, edited)).toEqual([]);
  });

  it("name the one proofing language of a variant, off when absent (TPL-14)", () => {
    const edited = structuredClone(saved);
    edited.variants.en.align_proofing = true;
    expect(changes(saved, edited)).toEqual([{ kind: "proofing", lang: "en" }]);
  });

  it("tpl_29 tell the languages whose marked template a save marks again", () => {
    const marked = structuredClone(saved);
    marked.variants.fr.template = "templates/fr.docx";
    marked.variants.fr.fields.client.target = "cc:formwork:client";
    marked.variants.en.template = "templates/en.docx";
    const edited = structuredClone(marked);
    expect(remarkedLanguages(marked, edited)).toEqual([]);
    edited.variants.fr.fields.client.label = "Customer";
    // English is not marked: its save changes no template.
    edited.variants.en.fields = { ref: { target: "text:REF" } };
    expect(remarkedLanguages(marked, edited)).toEqual(["fr"]);
    // A variant that keeps its original is marked, whatever its fields target.
    marked.variants.en.original = "originals/en.docx";
    edited.variants.en.original = "originals/en.docx";
    expect(remarkedLanguages(marked, edited)).toEqual(["fr", "en"]);
  });

  it("do not name the variant of a profile with one language", () => {
    const one = family("memo", "Memo");
    one.variants.fr.fields = { title: { target: "cc:Title" } };
    const edited = structuredClone(one);
    edited.variants.fr.fields.title.required = true;
    edited.default_lang = "fr";
    expect(changes(one, edited)).toEqual([{ kind: "field", name: "title", lang: null, parts: ["state"] }]);
  });
});
