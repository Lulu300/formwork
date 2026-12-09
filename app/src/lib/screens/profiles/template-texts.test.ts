import { describe, expect, it } from "vitest";

import type * as api from "$lib/api";
import { type MessageKey, translate } from "$lib/i18n";
import {
  canRevert,
  copiedFrom,
  editsOf,
  joined,
  lostTokens,
  renames,
  segments,
  textGroups,
  tokenName,
  warningsByText,
} from "./template-texts";

const fr = (key: MessageKey, params?: Record<string, string | number>) => translate("fr", key, params);

const text = (id: string, value: string, original: string | null = value, part: api.TextPart = "cover"): api.TemplateText => ({
  id,
  part,
  text: value,
  original,
  style: "Normal",
});

describe("template text segments", () => {
  it("tpl_32 read tokens, tabs and breaks as fixed, with a text before, between and after each", () => {
    expect(segments("Page {PAGE}\tsur {{x}}")).toEqual([
      { kind: "text", text: "Page " },
      { kind: "token", token: "PAGE" },
      { kind: "text", text: "" },
      { kind: "tab" },
      { kind: "text", text: "sur {x}" },
    ]);
    for (const broken of ["Page {PAGE", "Page }", "{}", "{a{b}"]) expect(segments(broken), broken).toBeNull();
  });

  it("tpl_32 write back what they read, a typed brace doubled", () => {
    for (const line of ["Version : {version}", "{PAGE}/{NUMPAGES}", "a\nb {{c}}", ""]) {
      expect(joined(segments(line) ?? [])).toBe(line);
    }
    const typed = (segments("{title}") ?? []).map((part) => (part.kind === "text" ? { ...part, text: "{x}" } : part));
    expect(joined(typed)).toBe("{{x}}{title}{{x}}");
  });

  it("tpl_32 name the tokens an edit loses, else none", () => {
    expect(lostTokens("Page {PAGE} sur {NUMPAGES}", "Page {PAGE} of {NUMPAGES}")).toBeNull();
    expect(lostTokens("Page {PAGE} sur {NUMPAGES}", "{NUMPAGES} {PAGE}")).toEqual(["{PAGE}", "{NUMPAGES}"]);
    expect(lostTokens("Diffusion", "Release {{draft}}")).toBeNull();
    expect(lostTokens("Diffusion", "Release {title}")).toEqual([]);
  });

  it("show a field by its label, a known item in the UI language, another field by its type", () => {
    const labels = { version: "Version du document" };
    expect(tokenName("version", labels, fr)).toBe("Version du document");
    expect(tokenName("PAGE", labels, fr)).toBe("N° de page");
    expect(tokenName("DATE", labels, fr)).toBe("DATE");
  });
});

describe("template text list", () => {
  it("groups the texts by part, headers and footers by number", () => {
    const texts = [
      text("footer2:0", "b", "b", "footer"),
      text("header1:0", "h", "h", "header"),
      text("document:3", "Version", "Version", "version_table"),
      text("footer1:0", "a", "a", "footer"),
      text("document:0", "Titre"),
    ];
    expect(textGroups(texts, fr).map((group) => [group.title, group.texts.map((line) => line.id)])).toEqual([
      ["Page de garde", ["document:0"]],
      ["Tableau des versions", ["document:3"]],
      ["En-tête 1", ["header1:0"]],
      ["Pied de page 1", ["footer1:0"]],
      ["Pied de page 2", ["footer2:0"]],
    ]);
  });

  it("tpl_35 says which lines also rename a place of the profile", () => {
    const variant: api.Variant = {
      fields: {
        access: { target: "choice:Accessibilité", options: ["Libre", "Limitée"] },
        title: { target: "text:TITRE" },
      },
      options: {},
      version_table: { header: ["Version"] },
    };
    expect(renames(text("document:1", "Accessibilité : {checkbox} Libre {checkbox} Limitée"), variant)).toEqual([
      { kind: "group", field: "access" },
      { kind: "option", field: "access" },
    ]);
    expect(renames(text("document:2", "Accessibilité"), variant)).toEqual([{ kind: "group", field: "access" }]);
    expect(renames(text("document:3", "Version", "Version", "version_table"), variant)).toEqual([{ kind: "column" }]);
    expect(renames(text("document:3", "Version", "Version", "version_table"), { ...variant, version_table: undefined })).toEqual([]);
    expect(renames(text("document:4", "Diffusion {title}"), variant)).toEqual([]);
  });

  it("goes back to an original only with the same tokens, and edits only changed lines", () => {
    expect(canRevert(text("a", "Release {version}", "Version {version}"))).toBe(true);
    expect(canRevert(text("a", "Release {version}", "Version"))).toBe(false);
    expect(canRevert(text("a", "Release", null))).toBe(false);
    const texts = [text("a", "One"), text("b", "Two")];
    expect(editsOf(texts, { a: "One", b: "Deux" })).toEqual([{ id: "b", text: "Deux" }]);
  });

  it("puts each warning under the line it names, the others at the top", () => {
    const warning = (message: string): api.Warning => ({ id: "TPL-31", message, location: null });
    const byText = warningsByText(
      [warning("Texte document:3 : les portions…"), warning("text document:31: the runs…"), warning("autre")],
      ["document:3", "document:31"],
    );
    expect(Object.fromEntries(Object.entries(byText).map(([id, list]) => [id, list.length]))).toEqual({
      "document:3": 1,
      "document:31": 1,
      "": 1,
    });
  });

  it("tpl_36 names the language a copied template's original is in", () => {
    const french = [text("document:0", "Rapport"), text("footer1:0", "Page {PAGE}", "Page {PAGE}", "footer")];
    const copy = french.map((line) => ({ ...line }));
    // Just copied: both read the same, so the default language is the source.
    expect(copiedFrom("en", copy, { fr: french }, "fr")).toBe("fr");
    expect(copiedFrom("fr", french, { en: copy }, "fr")).toBeNull();
    // Once translated, the copy reads less as the original than the source does.
    const translated = [{ ...copy[0], text: "Report" }, copy[1]];
    expect(copiedFrom("en", translated, { fr: french }, "en")).toBe("fr");
    expect(copiedFrom("fr", french, { en: translated }, "en")).toBeNull();
    // Another original: no copy.
    expect(copiedFrom("en", [text("document:0", "Report")], { fr: french }, "fr")).toBeNull();
  });
});
