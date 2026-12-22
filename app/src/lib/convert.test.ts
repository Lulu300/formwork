import { describe, expect, it } from "vitest";

import type { Converted } from "./api/convert";
import type { FormField } from "./api/documents";
import type { Conversion } from "./api/home";
import type { ProfileFamily, ProfileField, Variant } from "./api/profile";
import type { Output } from "./api/results";
import {
  allowedOnly,
  allowedOutputs,
  conversionSteps,
  defaultPdfSource,
  existingAnswer,
  existingByKind,
  filledCount,
  folderOf,
  formValues,
  inputFormat,
  isDefaultShown,
  isWebPage,
  keptNames,
  makesThemeOutput,
  missingFields,
  newestOnly,
  outcomeOf,
  outputFormat,
  outputFormats,
  choiceFields,
  freshChoices,
  placedOutput,
  switchDefault,
  wrongExtension,
  choicesSet,
  engineChoices,
  outputTarget,
  sourceOfChoice,
  pdfChoice,
  pdfFailure,
  pdfSourceKey,
  requestEngine,
  retryEngine,
  themeKey,
  prefill,
  profileStamp,
  rerunFolder,
  resultFiles,
  loadedValues,
  reloadValues,
  copiesOf,
  splitProperties,
  switchValues,
  usedFields,
  valueLines,
  toggleOutput,
  toggleWanted,
  wantedOutputs,
  withExtension,
  withPdf,
} from "./convert";
import { toggleChoice } from "./ui/choices";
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

  it("are what the variant allows: Word with a template, the web page with a theme (V4-D12)", () => {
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

describe("names kept beside existing outputs", () => {
  it("match each existing output by its extension, a web page among them", () => {
    const names = ["/w/a_2.docx", "/w/a_2.pdf", "/w/a_2.html"];
    const pdf = { path: "/w/a.pdf", modified: 1 };
    expect(keptNames({ document: { path: "/w/a.docx", modified: 1 }, pdf }, names)).toEqual({
      document: "a_2.docx",
      pdf: "a_2.pdf",
    });
    expect(keptNames({ document: { path: "/w/a.html", modified: 1 } }, names)).toEqual({ document: "a_2.html" });
    expect(keptNames({ pdf }, [])).toEqual({});
  });
});

describe("PDF source (V4-D12)", () => {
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

function field(key: string, extra: Partial<FormField> = {}): FormField {
  return { key, required: false, value: null, format: null, default: null, options: [], multiple: false, join: "line", word: true, ...extra };
}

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

describe("required fields", () => {
  const fields = [
    field("title", { required: true }),
    field("access", { required: true, default: "Internal" }),
    field("client"),
  ];

  it("lists the required fields without a value or a default", () => {
    expect(missingFields(fields, {})).toEqual(["title"]);
    expect(missingFields(fields, { title: "  " })).toEqual(["title"]);
    expect(missingFields(fields, { title: "Spec" })).toEqual([]);
  });

  it("prefills from the document and keeps what the user typed", () => {
    const withValues = [field("title", { value: "From file" }), field("version", { value: "1.2" })];
    expect(prefill(withValues)).toEqual({ title: "From file", version: "1.2" });
    expect(prefill(withValues, { title: "Typed", version: "", client: "ACME" })).toEqual({
      title: "Typed",
      version: "1.2",
    });
  });

  it("prefills the title the leading heading gives, which fills a required title", () => {
    // `form` gives the title of a document whose front matter has none from its `# Heading` (HDG-05).
    const fromHeading = [field("title", { required: true, value: "Mon rapport" }), field("version")];
    const values = prefill(fromHeading);
    expect(values).toEqual({ title: "Mon rapport", version: "" });
    expect(missingFields(fromHeading, values)).toEqual([]);
    // Left as shown, it is not sent and stays in the heading; a typed title is sent.
    expect(formValues(fromHeading, values)).toEqual({});
    expect(prefill(fromHeading, { title: "Typed" }).title).toBe("Typed");
    expect(formValues(fromHeading, { ...values, title: "Typed" })).toEqual({ title: "Typed" });
  });

  it("shows the profile default as the value, and does not write it back unless edited", () => {
    const owner = [field("owner", { default: "Acme" }), field("client", { value: "Beta", default: "Acme" })];
    const values = prefill(owner);
    expect(values).toEqual({ owner: "Acme", client: "Beta" });
    expect(isDefaultShown(owner[0], values.owner)).toBe(true);
    expect(isDefaultShown(owner[1], values.client)).toBe(false);
    expect(formValues(owner, values)).toEqual({});
    expect(isDefaultShown(owner[0], "Other")).toBe(false);
    expect(formValues(owner, { ...values, owner: "Other" })).toEqual({ owner: "Other" });
    // Emptied, the field falls back to the default in the engine: nothing to send.
    expect(formValues(owner, { ...values, owner: "" })).toEqual({});
    // A required field with a default is never missing.
    expect(missingFields([field("owner", { required: true, default: "Acme" })], { owner: "" })).toEqual([]);
  });

  it("shows the day of a date default as an ISO day and sends a picked one", () => {
    const deadline = [field("deadline", { format: "d MMMM yyyy", default: "2026-12-13" })];
    const values = prefill(deadline);
    expect(values.deadline).toBe("2026-12-13");
    expect(formValues(deadline, values)).toEqual({});
    expect(formValues(deadline, { deadline: "20 décembre 2026" })).toEqual({ deadline: "20 décembre 2026" });
  });

  it("gives the new variant's default to an unedited default, and keeps an edited value", () => {
    const french = [field("owner", { default: "Direction" }), field("client", { default: "Acme" })];
    const english = [field("owner", { default: "Operations" }), field("client", { default: "Beta" })];
    const values = { ...prefill(french), client: "Typed" };
    expect(switchValues(english, values, french)).toEqual({ owner: "Operations", client: "Typed" });
    expect(loadedValues(null, english, values, french).owner).toBe("Operations");
  });

  it("keeps what the user edited over a default when the document reloads", () => {
    const before = [field("owner", { default: "Acme" })];
    const after = [field("owner", { value: "Beta", default: "Acme" })];
    expect(reloadValues(before, after, { owner: "Acme" })).toEqual({ owner: "Beta" });
    expect(reloadValues(before, after, { owner: "Typed" })).toEqual({ owner: "Typed" });
  });

  it("sends the values of a field with several values one per line", () => {
    const scope = [field("scope", { multiple: true, options: ["Europe", "Asie"], value: "Europe" })];
    expect(valueLines("Europe\n\nAsie\n")).toEqual(["Europe", "Asie"]);
    expect(formValues(scope, { scope: toggleChoice(scope[0].options, valueLines("Europe"), "Asie").join("\n") })).toEqual({
      scope: "Europe\nAsie",
    });
    // An option of another variant gives way; lines that are all options stay.
    expect(prefill(scope, { scope: "Europe\nAsie" }).scope).toBe("Europe\nAsie");
    expect(prefill(scope, { scope: "Europe\nMars" }).scope).toBe("Europe");
    // Without options, the lines are free text.
    const documents = [field("related", { multiple: true })];
    expect(prefill(documents, { related: "Spec A\nSpec B" }).related).toBe("Spec A\nSpec B");
    expect(formValues(documents, { related: "Spec A\nSpec B" })).toEqual({ related: "Spec A\nSpec B" });
  });

  it("sends the version the cover shows only when the user changes it", () => {
    // `form` gives the higher of `version` and the history (FMT-10).
    const shown = [field("version", { value: "1.01" })];
    expect(formValues(shown, prefill(shown))).toEqual({});
    expect(formValues(shown, { version: "1.02" })).toEqual({ version: "1.02" });
  });
});

describe("fields of theme outputs (WP-56 §1)", () => {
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

describe("variant switch", () => {
  const french = [field("titre", { value: "Rapport" }), field("auteur")];
  const english = [field("title", { value: "Report" }), field("titre", { value: "Rapport" })];

  it("keeps what the user typed, also for fields the other variant lacks", () => {
    let values = switchValues(french, {});
    expect(values).toEqual({ titre: "Rapport", auteur: "" });
    values = { ...values, titre: "Typed", auteur: "Lulu" };

    values = switchValues(english, values);
    expect(values).toEqual({ titre: "Typed", auteur: "Lulu", title: "Report" });
    // The conversion sends the changed fields of the variant shown only.
    expect(formValues(english, values)).toEqual({ titre: "Typed" });

    values = switchValues(french, values);
    expect(formValues(french, values)).toEqual({ titre: "Typed", auteur: "Lulu" });
  });

  it("shows a choice in the options of the variant shown", () => {
    // `form` gives the document's `Limitée` as the English option at its place (TPL-22).
    const fr = [field("access", { value: "Limitée", options: ["Libre", "Limitée"] })];
    const en = [field("access", { value: "Restricted", options: ["Public", "Restricted"] })];
    const values = switchValues(en, switchValues(fr, {}));
    expect(values.access).toBe("Restricted");
    expect(formValues(en, values)).toEqual({});
    expect(switchValues(en, { access: "Public" }).access).toBe("Public");
  });

  it("reloads when the profile in use is saved meanwhile, not when the list is only read again", () => {
    const variant = (required: boolean) => ({ fields: { titre: { required } } }) as unknown as Variant;
    const corp = (change: Partial<ProfileFamily> = {}): ProfileFamily => ({
      id: "corp",
      name: "Corp",
      default_lang: "fr",
      modified: "2026-11-18T10:00:00Z",
      variants: { fr: variant(false), en: variant(false) },
      ...change,
    });
    const shown = profileStamp(corp(), "fr");
    expect(profileStamp(corp(), "fr")).toBe(shown);
    expect(profileStamp(corp({ modified: "2026-11-18T10:05:00Z" }), "fr")).not.toBe(shown);
    expect(profileStamp(corp({ variants: { fr: variant(true), en: variant(false) } }), "fr")).not.toBe(shown);
    expect(profileStamp(corp({ output_name: "{title}" }), "fr")).not.toBe(shown);
    expect(profileStamp(undefined, "fr")).toBe("");
  });

  it("counts the fields filled, a profile default included", () => {
    const fields = [field("title"), field("access", { default: "Internal" }), field("client")];
    expect(filledCount(fields, { title: "Spec", client: " " })).toBe(2);
  });
});

describe("existing outputs", () => {
  const docx = { path: "/out/a.docx", modified: 1 };
  const pdf = { path: "/out/a.PDF", modified: null };

  it("are asked about as the document and the PDF", () => {
    expect(existingByKind([docx, pdf])).toEqual({ document: docx, pdf });
    expect(existingByKind([pdf])).toEqual({ document: undefined, pdf });
  });

  it("run as one conversion when both get the same choice", () => {
    expect(conversionSteps(["docx", "pdf"], { document: "keep_both", pdf: "keep_both" })).toEqual([
      { to: ["docx", "pdf"], on_existing: "keep_both" },
    ]);
    expect(conversionSteps(["docx", "pdf"], { pdf: "replace" })).toEqual([
      { to: ["docx", "pdf"], on_existing: "replace" },
    ]);
    expect(conversionSteps(["docx"], { document: "replace", pdf: "keep_both" })).toEqual([
      { to: ["docx"], on_existing: "replace" },
    ]);
  });

  it("save as the rule the choice shown when Don't ask again was ticked", () => {
    const both = { document: docx, pdf };
    const state = (rememberedOn: "document" | "pdf" | null, samePdf = false) => ({
      choices: { document: "replace" as const, pdf: "keep_both" as const },
      samePdf,
      rememberedOn,
    });
    expect(existingAnswer(both, state("pdf"))).toEqual({ document: "replace", pdf: "keep_both", remember: "keep_both" });
    expect(existingAnswer(both, state("document"))).toMatchObject({ remember: "replace" });
    expect(existingAnswer(both, state(null))).toMatchObject({ remember: undefined });
    // "Do the same for the PDF" gives the PDF the document's choice.
    expect(existingAnswer(both, state("document", true))).toEqual({ document: "replace", pdf: "replace", remember: "replace" });
    // Only the PDF exists: its step is the only one.
    expect(existingAnswer({ pdf }, state("pdf", true))).toEqual({ document: undefined, pdf: "keep_both", remember: "keep_both" });
  });

  it("run the document, then the PDF alone, when the choices differ", () => {
    expect(conversionSteps(["md", "pdf"], { document: "replace", pdf: "keep_both" })).toEqual([
      { to: ["md"], on_existing: "replace" },
      { to: ["pdf"], on_existing: "keep_both" },
    ]);
  });
});

describe("written beside a failed PDF", () => {
  it("is a web page for an HTML file, else the document", () => {
    expect(isWebPage("/w/rapport.html")).toBe(true);
    expect(isWebPage("/w/page.HTM")).toBe(true);
    expect(isWebPage("/w/rapport.docx")).toBe(false);
  });
});

describe("result states", () => {
  const written = (extra: Partial<Converted> = {}): Output<Converted> => ({
    value: { output: "/out/a.docx", images: [], review: null, profile: "corp", lang: "fr", input_updated: true, ...extra },
    warnings: [{ id: "IMG-01", message: "missing", location: null }],
  });
  const failure = { key: "unsupported.typst", message: "Typst comes later", detail: "typst" };

  it("are done, or partial when the PDF failed after the document", () => {
    expect(outcomeOf("/in/a.md", written()).status).toBe("done");
    const partial = outcomeOf("/in/a.md", written({ pdf_error: failure }));
    expect(partial.status).toBe("partial");
  });

  it("become done once the PDF is made again, with the warnings of both", () => {
    const pdf: Output<Converted> = {
      value: { ...written().value, output: "/out/a.pdf", pdf: "/out/a.pdf", pdf_engine: "libreoffice" },
      warnings: [{ id: "PDF-01", message: "slow", location: null }],
    };
    const retried = withPdf(written({ pdf_error: failure }), pdf);
    expect(retried.value).toMatchObject({ output: "/out/a.docx", pdf: "/out/a.pdf", pdf_engine: "libreoffice" });
    expect(retried.value.pdf_error).toBeUndefined();
    expect(retried.warnings.map((w) => w.id)).toEqual(["IMG-01", "PDF-01"]);
    expect(outcomeOf("/in/a.md", retried).status).toBe("done");
  });

  it("stay partial with the new error when the PDF fails again", () => {
    const again = withPdf(written(), pdfFailure({ message: "Word is busy", kind: "other", subject: null }));
    expect(again.value.pdf_error).toEqual({ key: "", message: "Word is busy", detail: "Word is busy" });
    expect(again.value.pdf).toBeUndefined();
    expect(outcomeOf("/in/a.md", again).status).toBe("partial");
  });

  it("keep the engine a failed PDF was asked of, so a theme PDF retries from the theme", () => {
    const theme = written({ pdf_engine: "theme", pdf_error: { key: "pdf.failed", message: "m", detail: "d" } });
    const again = withPdf(theme, pdfFailure({ message: "Typst failed", kind: "other", subject: null }));
    expect(again.value.pdf_engine).toBe("theme");
  });

  it("keep the technical detail of a failed retry apart from its sentence", () => {
    const error = {
      message: "Word n’a pas pu exporter le PDF. Détail technique : (-1728)",
      summary: "Word n’a pas pu exporter le PDF",
      detail: "(-1728)",
      kind: "other" as const,
      subject: null,
    };
    expect(pdfFailure(error)).toEqual({ key: "", message: "Word n’a pas pu exporter le PDF", detail: "(-1728)" });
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

describe("the document properties group (4.10)", () => {
  const form = (key: string, extra: Partial<FormField> = {}): FormField => ({
    key,
    required: false,
    value: null,
    format: null,
    default: null,
    options: [],
    multiple: false,
    join: "line",
    word: true,
    ...extra,
  });
  const profileFields: Record<string, ProfileField> = {
    title: { target: "cc:formwork:title" },
    subtitle: { target: "cc:formwork:subtitle" },
    "title-2": { source: "title", target: "prop:Title" },
    company: { target: "prop:Company", default: "ACME" },
    subject: { source: "subtitle", target: "prop:Subject" },
    summary: { target: "cc:formwork:summary" },
  };
  const fields = Object.keys(profileFields).map((key) => form(key));

  it("puts the property fields in a group, apart from the main ones", () => {
    const { main, properties } = splitProperties(fields, profileFields);
    expect(main.map((field) => field.key)).toEqual([
      "title",
      "subtitle",
      "summary",
    ]);
    expect(properties.map((field) => field.key)).toEqual(["title-2", "company", "subject"]);
  });

  it("lists a property field that copies another field in the group, no longer hides it", () => {
    const { properties } = splitProperties(fields, profileFields);
    expect(properties.map((field) => field.key)).toEqual(["title-2", "company", "subject"]);
  });

  it("names the field each copy takes its value from", () => {
    expect(copiesOf(fields, profileFields)).toEqual({ "title-2": "title", subject: "subtitle" });
  });

  it("makes the second of two plain fields reading one key a copy of the first", () => {
    const twins = {
      date: { target: "cc:formwork:date" },
      issued: { source: "date", target: "cc:formwork:issued" },
    } as Record<string, ProfileField>;
    expect(copiesOf([form("issued"), form("date")], twins)).toEqual({ issued: "date" });
    const lone = { a: { source: "foo", target: "cc:a" }, b: { source: "foo", target: "cc:b" } } as Record<string, ProfileField>;
    expect(copiesOf([form("a"), form("b")], lone)).toEqual({ b: "a" });
  });

  it("types in a plain field rather than in a property one that reads the same key", () => {
    const both = {
      a: { source: "x", target: "prop:Subject" },
      b: { source: "x", target: "cc:b" },
    } as Record<string, ProfileField>;
    expect(copiesOf([form("a"), form("b")], both)).toEqual({ a: "b" });
  });

  it("sends nothing for a copy", () => {
    const copies = copiesOf(fields, profileFields);
    const typed = fields.filter((field) => !(field.key in copies));
    const values = { title: "New", "title-2": "New", company: "ACME", subject: "S" };
    expect(Object.keys(formValues(typed, values))).not.toContain("title-2");
    expect(formValues(typed, values).title).toBe("New");
  });

  it("a file changed on disk updates untouched property fields and keeps typed ones", () => {
    const before = [form("company", { value: "ACME" }), form("manager", { value: "Ann" }), form("title-2", { value: "T" })];
    const after = [form("company", { value: "Beta" }), form("manager", { value: "Bob" }), form("title-2", { value: "U" })];
    const values = { company: "ACME", manager: "Me", "title-2": "T" };
    expect(loadedValues(before, after, values)).toEqual({ company: "Beta", manager: "Me", "title-2": "U" });
  });

  it("shows everything in the main part without a variant", () => {
    expect(splitProperties(fields, undefined).main).toHaveLength(fields.length);
  });
});

describe("a file changed on disk", () => {
  it("takes the new document values except in the fields the user typed", () => {
    const before = [field("title", { value: "Old" }), field("version", { value: "1" }), field("author")];
    const after = [field("title", { value: "New" }), field("version", { value: "2" }), field("client", { value: "ACME" })];
    // The user typed a version; the title still shows the document's.
    const values = { title: "Old", version: "9", author: "Lulu" };
    expect(reloadValues(before, after, values)).toEqual({
      title: "New",
      version: "9",
      author: "Lulu",
      client: "ACME",
    });
  });
});

describe("the values after a form is loaded", () => {
  it("updates an untouched field from the changed file, as the work screen does", () => {
    const shown = [field("title", { value: "Old" }), field("version", { value: "1" })];
    const values = { ...switchValues(shown, {}), version: "9" };
    const changed = [field("title", { value: "New" }), field("version", { value: "2" })];
    expect(loadedValues(shown, changed, values)).toEqual({ title: "New", version: "9" });
    // A new profile or variant, not a changed file, keeps all the values.
    expect(loadedValues(null, changed, values)).toEqual({ title: "Old", version: "9" });
  });
});

describe("options of one conversion (WP-187a)", () => {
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
    expect(wrongExtension("a.txt", "md", word)).toBeNull(); // a document alone is not checked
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
