import { describe, expect, it } from "vitest";

import type { Converted } from "./api/convert";
import type { Conversion } from "./api/home";
import type { Variant } from "./api/profile";
import {
  allowedOnly,
  allowedOutputs,
  choiceFields,
  choicesSet,
  defaultPdfSource,
  engineChoices,
  folderOf,
  freshChoices,
  inputFormat,
  makesThemeOutput,
  newestOnly,
  outputFormat,
  outputFormats,
  outputTarget,
  pdfChoice,
  pdfSourceKey,
  placedOutput,
  requestEngine,
  rerunFolder,
  resultFiles,
  retryEngine,
  sourceOfChoice,
  switchDefault,
  themeKey,
  toggleOutput,
  toggleWanted,
  usedFields,
  wantedOutputs,
  withExtension,
  wrongExtension,
} from "./convert";
import { field } from "./convert-fixtures";
import { missingFields } from "./form-values";
import { rerunProfile } from "./work.svelte";

const WORD = allowedOutputs("md", "word");

const BOTH = allowedOutputs("md", "word+theme");

const THEME = allowedOutputs("md", "theme");

const DOCUMENT_ONLY = allowedOnly(wantedOutputs(["docx"]), WORD);

describe("output check boxes", () => {
  it("start with the Settings formats, the document standing for either format", () => {
    expect(outputFormats("md", DOCUMENT_ONLY)).toEqual(["docx"]);
    expect(outputFormats("docx", DOCUMENT_ONLY)).toEqual(["md"]);
    expect(allowedOnly(wantedOutputs(["docx", "pdf"]), WORD)).toEqual({ document: true, pdf: true, html: false });
    expect(allowedOnly(wantedOutputs(["pdf"]), WORD)).toEqual({ document: false, pdf: true, html: false });
  });

  it("are what the variant allows: Word with a template, the web page with a theme", () => {
    expect(WORD).toEqual({ document: true, pdf: true, html: false });
    expect(BOTH).toEqual({ document: true, pdf: true, html: true });
    expect(THEME).toEqual({ document: false, pdf: true, html: true });
    // A Word input gives Markdown and PDF, never a web page.
    expect(allowedOutputs("docx", "word+theme")).toEqual({ document: true, pdf: true, html: false });
  });

  it("keep the Settings formats the variant allows, else PDF", () => {
    const all = wantedOutputs(["docx", "pdf", "html"]);
    expect(allowedOnly(all, BOTH)).toEqual(all);
    expect(allowedOnly(all, WORD)).toEqual({ document: true, pdf: true, html: false });
    // A language without a Word template drops Word; with nothing left, PDF.
    expect(allowedOnly(wantedOutputs(["docx"]), THEME)).toEqual({ document: false, pdf: true, html: false });
    expect(allowedOnly(wantedOutputs(["html"]), WORD)).toEqual({ document: false, pdf: true, html: false });
    expect(allowedOnly(wantedOutputs([]), BOTH)).toEqual({ document: false, pdf: true, html: false });
  });

  it("always name a format, so an output name never chooses one", () => {
    const wishes = [[], ["docx"], ["pdf"], ["html"], ["docx", "pdf", "html"]] as const;
    for (const allowed of [WORD, BOTH, THEME]) {
      for (const formats of wishes) {
        expect(outputFormats("md", allowedOnly(wantedOutputs([...formats]), allowed))).not.toEqual([]);
      }
    }
  });

  it("list the document first, then the PDF, then the web page", () => {
    const both = toggleOutput(DOCUMENT_ONLY, "pdf", true);
    expect(outputFormats("md", both)).toEqual(["docx", "pdf"]);
    expect(outputFormats("docx", both)).toEqual(["md", "pdf"]);
    const pdf = toggleOutput(both, "document", false);
    expect(outputFormats("md", pdf)).toEqual(["pdf"]);
    expect(outputFormats("md", toggleOutput(pdf, "html", true))).toEqual(["pdf", "html"]);
  });

  it("bring Word back with a language that has a Word template, after a change elsewhere (SPEC §14)", () => {
    const wanted = wantedOutputs(["docx", "pdf", "html"]);
    // In a language without a Word template, the user unchecks the web page.
    const inSpanish = toggleWanted(wanted, THEME, "html", false);
    expect(allowedOnly(inSpanish, THEME)).toEqual({ document: false, pdf: true, html: false });
    // Back in a language with both parts, Word is checked again.
    expect(allowedOnly(inSpanish, BOTH)).toEqual({ document: true, pdf: true, html: false });
    // Unchecking the last box shown changes nothing.
    const pdfOnly = toggleWanted(inSpanish, THEME, "pdf", false);
    expect(pdfOnly).toBe(inSpanish);
  });

  it("keep at least one box checked", () => {
    expect(toggleOutput(DOCUMENT_ONLY, "document", false)).toEqual(DOCUMENT_ONLY);
    const pdf = { document: false, pdf: true, html: false };
    expect(toggleOutput(pdf, "pdf", false)).toEqual(pdf);
  });
});

describe("PDF source", () => {
  const variant = (pdf?: "default"): Variant => ({ body: null, fields: {}, options: {}, theme: pdf ? { pdf } : {} });

  it("is the only part a variant has, else Word unless its theme is the default", () => {
    expect(defaultPdfSource("word")).toBe("word");
    expect(defaultPdfSource("theme")).toBe("theme");
    expect(defaultPdfSource("word+theme", variant())).toBe("word");
    expect(defaultPdfSource("word+theme", variant("default"))).toBe("theme");
  });

  it("follows the document's `formwork: pdf` with both parts, never without the part", () => {
    expect(defaultPdfSource("word+theme", variant(), "theme")).toBe("theme");
    expect(defaultPdfSource("word+theme", variant("default"), "word")).toBe("word");
    expect(defaultPdfSource("word", variant(), "theme")).toBe("word");
    expect(defaultPdfSource("theme", variant(), "word")).toBe("theme");
  });

  it("asks for the theme, else the engine the user chose in Settings", () => {
    expect(pdfChoice("theme", "libreoffice", false)).toBe("theme");
    expect(pdfChoice("word", "libreoffice", true)).toBe("libreoffice");
    expect(pdfChoice("word", "word", false)).toBe("word");
  });

  it("with Settings on Automatic, names no engine, as 4.0: the profile's LibreOffice applies, never Word", () => {
    const office: Variant = { body: null, fields: {}, options: { pdf_engine: "libreoffice" } };
    expect(pdfChoice("word", null, themeKey(office, null), office)).toBeUndefined();
    expect(pdfChoice("word", null, themeKey(office, "word"), office)).toBeUndefined();
  });

  it("against a theme key, takes the document's Word engine first", () => {
    const office: Variant = { body: null, fields: {}, options: { pdf_engine: "word" } };
    expect(pdfChoice("word", null, true, office, "libreoffice")).toBe("libreoffice");
    expect(pdfChoice("word", "word", true, office, "libreoffice")).toBe("word");
  });

  it("carries no engine without a PDF, even with a theme source left from an unticked box (PDF-10)", () => {
    const wordOnly = { document: true, pdf: false, html: false };
    expect(requestEngine(wordOnly, pdfChoice("theme", null, false))).toBeUndefined();
    expect(requestEngine(wordOnly, "libreoffice")).toBeUndefined();
    expect(requestEngine({ ...wordOnly, pdf: true }, pdfChoice("theme", null, false))).toBe("theme");
    expect(requestEngine({ ...wordOnly, pdf: true }, null)).toBeUndefined();
  });

  it("retries a PDF from Word with the Settings engine, else the engine it used, never the theme", () => {
    expect(retryEngine("word", "libreoffice")).toBe("word");
    expect(retryEngine(null, "libreoffice", "auto")).toBe("libreoffice");
    expect(retryEngine(null, undefined, "auto")).toBe("auto");
    expect(retryEngine(null, "theme", undefined)).toBeUndefined();
  });

  it("against a theme key, keeps the variant's engine, else auto, so Word never turns into the theme", () => {
    const office: Variant = { body: null, fields: {}, options: { pdf_engine: "libreoffice" }, theme: { pdf: "default" } };
    expect(themeKey(office, null)).toBe(true);
    expect(pdfChoice("word", null, true, office)).toBe("libreoffice");
    const plain: Variant = { body: null, fields: {}, options: {} };
    expect(themeKey(plain, "theme")).toBe(true);
    expect(pdfChoice("word", null, true, plain)).toBe("auto");
    // The document's `formwork: pdf: word` sets the variant's theme default aside.
    expect(themeKey(office, "word")).toBe(false);
  });

  it("puts a PDF made apart beside its document", () => {
    expect(withExtension("/w/Report-V1.2.docx", "pdf")).toBe("/w/Report-V1.2.pdf");
    expect(withExtension("/w/notes.html", "pdf")).toBe("/w/notes.pdf");
    expect(withExtension("/w.d/README", "pdf")).toBe("/w.d/README.pdf");
  });
});

describe("PDF source key", () => {
  it("changes with the profile, the language and what the language can produce", () => {
    const es = { id: "acme", lang: "es" };
    expect(pdfSourceKey(es, "theme", true)).not.toBe(pdfSourceKey(es, "word+theme", true));
    expect(pdfSourceKey(es, "theme", true)).toBe(pdfSourceKey({ ...es }, "theme", true));
    expect(pdfSourceKey(es, "theme", false)).not.toBe(pdfSourceKey(es, "theme", true));
    expect(pdfSourceKey({ id: "paper", lang: "fr", theme: true }, "theme", true)).not.toBe(
      pdfSourceKey({ id: "paper", lang: "fr" }, "theme", true),
    );
  });
});

describe("output folder", () => {
  it("writes next to the input without a Settings folder", () => {
    expect(outputTarget(null, null)).toEqual({});
  });

  it("lets ops name the files in the Settings folder", () => {
    expect(outputTarget(null, "/out")).toEqual({ output_dir: "/out" });
  });

  it("prefers the folder chosen for this file", () => {
    expect(outputTarget("/mine", "/out")).toEqual({ output_dir: "/mine" });
    expect(outputTarget("/mine", null)).toEqual({ output_dir: "/mine" });
  });

  it('is chosen by "Convert again" only when the last output went elsewhere', () => {
    // Written where the outputs go anyway (next to the input, the Settings folder or the
    // pinned folder's one), a `_2` name included: nothing to go back from.
    expect(rerunFolder("/docs/report_2.docx", "/docs")).toBeNull();
    expect(rerunFolder("/out/report.docx", "/out/")).toBeNull();
    expect(rerunFolder("C:\\out\\report.docx", "C:\\out")).toBeNull();
    // Written to a folder the user had chosen: kept, with "Use the default" offered.
    expect(rerunFolder("/elsewhere/report.docx", "/docs")).toBe("/elsewhere");
  });
});

describe("stale answers", () => {
  it("keeps only the answer to the newest request", () => {
    const guard = newestOnly();
    const first = guard.start();
    expect(first()).toBe(true);
    const second = guard.start();
    expect(first()).toBe(false);
    expect(second()).toBe(true);
  });
});

describe("result files", () => {
  const converted = (extra: Partial<Converted>): Converted => ({
    output: "/docs/a.md",
    images: [],
    review: null,
    profile: "default",
    lang: "en",
    input_updated: false,
    ...extra,
  });

  it("lists the document, the PDF with its engine, the review file and the images", () => {
    const all = converted({
      pdf: "/docs/a.pdf",
      pdf_engine: "libreoffice",
      review: "/docs/a.review.md",
      images: ["/docs/img/one.png"],
    });
    expect(resultFiles(all)).toEqual([
      { kind: "document", path: "/docs/a.md" },
      { kind: "pdf", path: "/docs/a.pdf", engine: "libreoffice" },
      { kind: "review", path: "/docs/a.review.md" },
      { kind: "image", path: "/docs/img/one.png" },
    ]);
  });

  it("lists a PDF asked for alone once", () => {
    const pdf = converted({ output: "/docs/a.pdf", pdf: "/docs/a.pdf", pdf_engine: "word" });
    expect(resultFiles(pdf)).toEqual([{ kind: "pdf", path: "/docs/a.pdf", engine: "word" }]);
  });

  it("lists the web page after the PDF, and a web page asked for alone once", () => {
    const theme = converted({ output: "/docs/a.html", pdf: "/docs/a.pdf", pdf_engine: "theme", html: "/docs/a.html" });
    expect(resultFiles(theme)).toEqual([
      { kind: "pdf", path: "/docs/a.pdf", engine: "theme" },
      { kind: "html", path: "/docs/a.html" },
    ]);
    const both = converted({ output: "/docs/a.docx", html: "/docs/a.html" });
    expect(resultFiles(both).map((file) => file.kind)).toEqual(["document", "html"]);
  });
});

describe("output type", () => {
  it("converts Markdown to Word and Word to Markdown", () => {
    expect(inputFormat("/docs/spec.md")).toBe("md");
    expect(inputFormat("C:\\docs\\Notes.MARKDOWN")).toBe("md");
    expect(inputFormat("/docs/report.docx")).toBe("docx");
    expect(inputFormat("/docs/macro.DOCM")).toBe("docx");
    expect(outputFormat("md")).toBe("docx");
    expect(outputFormat("docx")).toBe("md");
  });

  it("refuses other files", () => {
    expect(inputFormat("/docs/old.doc")).toBeNull();
    expect(inputFormat("/docs/notes.txt")).toBeNull();
    expect(inputFormat("/docs/md")).toBeNull();
    expect(inputFormat("/docs.md/readme")).toBeNull();
  });

  it("shows the folder of the input", () => {
    expect(folderOf("/docs/spec.md")).toBe("/docs");
    expect(folderOf("C:\\docs\\spec.md")).toBe("C:\\docs");
    expect(folderOf("/spec.md")).toBe("/");
  });
});

describe("fields of theme outputs", () => {
  const fields = [field("title", { word: false, required: true }), field("client")];

  it("are used only when the conversion makes a theme output", () => {
    const pdf = { document: false, pdf: true, html: false };
    expect(makesThemeOutput(pdf, "theme")).toBe(true);
    expect(makesThemeOutput(pdf, "word")).toBe(false);
    expect(makesThemeOutput({ document: true, pdf: false, html: true }, "word")).toBe(true);
    expect(usedFields(fields, true)).toEqual(fields);
    expect(usedFields(fields, false).map((f) => f.key)).toEqual(["client"]);
    // A Word output does not ask for a field it never writes.
    expect(missingFields(usedFields(fields, false), {})).toEqual([]);
  });
});

describe("convert again", () => {
  const last = (fields: Partial<Conversion>): Conversion =>
    ({ input: "/docs/a.md", profile: "", lang: "fr", formats: ["pdf"], ...fields }) as Conversion;

  it("keeps the variant and the language of the last conversion", () => {
    expect(rerunProfile(last({ profile: "acme" }), { lang: "en", source: "guess" })).toEqual({
      id: "acme",
      lang: "fr",
      reason: "picked",
    });
    const theme = rerunProfile(last({ theme: "report" }), { lang: "en", source: "guess" });
    expect(theme).toEqual({ id: "report", lang: "fr", reason: "picked", theme: true });
  });

  it("gives a built-in theme of an unknown language the language the file shows now, never und", () => {
    const unknown = last({ theme: "report", lang: "und" });
    expect(rerunProfile(unknown, { lang: "de", source: "front_matter" }).lang).toBe("de");
    expect(rerunProfile(unknown, null).lang).toBe("");
  });
});

describe("options of one conversion", () => {
  const all = { ...freshChoices(), layoutOff: true, typographyOff: true, math: "off", mermaid: "on", output: " out/report.docx " } as const;

  it("sends nothing for options left at the default", () => {
    expect(choiceFields(freshChoices(), "md", "/out")).toEqual({});
    expect(choiceFields(freshChoices(), "docx", "/out")).toEqual({});
    expect(choicesSet(freshChoices())).toBe(0);
  });

  it("sends each Markdown option for a Markdown input, the output trimmed", () => {
    expect(choiceFields(all, "md", "/out")).toEqual({
      output: "out/report.docx",
      skip_layout: true,
      skip_typography: true,
      math: false,
      mermaid: true,
    });
    expect(choicesSet(all)).toBe(5);
    expect(choicesSet({ ...freshChoices(), engine: "word" })).toBe(1);
  });

  it("sends only the output name for a Word input, which would warn PDF-10 for the others", () => {
    expect(choiceFields(all, "docx", "/out")).toEqual({ output: "out/report.docx" });
  });

  it("offers `auto`, the engines found and the theme only where the screen can make it", () => {
    expect(engineChoices(["libreoffice"], false)).toEqual(["auto", "libreoffice"]);
    expect(engineChoices(["word", "libreoffice", "onlyoffice"], true)).toEqual([
      "auto",
      "word",
      "libreoffice",
      "onlyoffice",
      "theme",
    ]);
    expect(engineChoices(null, false)).toEqual(["auto", "word", "libreoffice", "onlyoffice"]);
    expect(engineChoices([], false)).toEqual(["auto"]);
  });

  it("tells which PDF source an engine stands for", () => {
    expect(sourceOfChoice(null)).toBeNull();
    expect(sourceOfChoice("theme")).toBe("theme");
    expect(sourceOfChoice("auto")).toBe("word");
    expect(sourceOfChoice("onlyoffice")).toBe("word");
  });

  it("writes a bare output name in the output folder, and keeps a path as typed", () => {
    const bare = { ...freshChoices(), output: "report.docx" };
    expect(choiceFields(bare, "md", "/work/out").output).toBe("/work/out/report.docx");
    expect(choiceFields(bare, "md", "C:\\Work\\out").output).toBe("C:\\Work\\out\\report.docx");
    expect(placedOutput("sub/report.docx", "/work/out")).toBe("sub/report.docx");
    expect(placedOutput("/abs/report.docx", "/work/out")).toBe("/abs/report.docx");
    expect(placedOutput("C:\\x\\r.docx", "/work/out")).toBe("C:\\x\\r.docx");
  });

  it("starts each file with no option set, never sharing the object", () => {
    const first = freshChoices();
    first.math = "off";
    first.output = "a.docx";
    expect(choicesSet(first)).toBe(2);
    expect(freshChoices()).toEqual({ ...freshChoices(), math: "default", output: "" });
    expect(choicesSet(freshChoices())).toBe(0);
  });

  it("names the extensions that fit the formats when the output name has another one", () => {
    const word = { document: true, pdf: false, html: false };
    // A document alone takes no extension or an unknown one, never another format's.
    for (const name of ["a.txt", "a", "A.DOCX"]) expect(wrongExtension(name, "md", word)).toBeNull();
    for (const name of ["a.pdf", "a.md", "a.Docm", "a.html"]) expect(wrongExtension(name, "md", word)).toEqual(["docx"]);
    expect(wrongExtension("a.markdown", "docx", word)).toBeNull();
    for (const name of ["a.pdf", "a.docx", "a.docm"]) expect(wrongExtension(name, "docx", word)).toEqual(["md", "markdown"]);
    expect(wrongExtension("a", "md", { ...word, pdf: true })).toEqual(["docx"]);
    expect(wrongExtension("a.pdf", "md", { ...word, pdf: true })).toEqual(["docx"]);
    expect(wrongExtension("A.DOCX", "md", { ...word, pdf: true })).toBeNull();
    expect(wrongExtension("a.docx", "md", { document: false, pdf: true, html: true })).toEqual(["pdf"]);
    expect(wrongExtension("a.pdf", "docx", { document: true, pdf: true, html: false })).toEqual(["md", "markdown"]);
    expect(wrongExtension("a.pdf", "md", { document: false, pdf: false, html: true })).toEqual(["html", "htm"]);
    expect(wrongExtension("  ", "md", { ...word, pdf: true })).toBeNull();
  });

  it("shows the document's value as the default of a switch when its front matter sets one", () => {
    expect(switchDefault(null, true)).toEqual({ on: true, fromDocument: false });
    expect(switchDefault(undefined, false)).toEqual({ on: false, fromDocument: false });
    expect(switchDefault(false, true)).toEqual({ on: false, fromDocument: true });
    expect(switchDefault(true, false)).toEqual({ on: true, fromDocument: true });
  });
});
