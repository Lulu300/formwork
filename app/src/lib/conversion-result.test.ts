import { describe, expect, it } from "vitest";

import type { Converted } from "./api/convert";
import type { Output } from "./api/results";
import {
  conversionSteps,
  existingAnswer,
  existingByKind,
  isWebPage,
  keptNames,
  outcomeOf,
  pdfFailure,
  withPdf,
} from "./conversion-result";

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
