import { describe, expect, it } from "vitest";

import type { Converted, FormField } from "./api";
import {
  DEFAULT_OUTPUTS,
  folderOf,
  inFolder,
  inputFormat,
  joinPath,
  missingFields,
  outputFormat,
  outputFormats,
  prefill,
  preselectProfile,
  resultFiles,
  toggleOutput,
} from "./convert";

describe("output check boxes", () => {
  it("start with the document only", () => {
    expect(outputFormats("md", DEFAULT_OUTPUTS)).toEqual(["docx"]);
    expect(outputFormats("docx", DEFAULT_OUTPUTS)).toEqual(["md"]);
  });

  it("list the document first, then the PDF", () => {
    const both = toggleOutput(DEFAULT_OUTPUTS, "pdf", true);
    expect(outputFormats("md", both)).toEqual(["docx", "pdf"]);
    expect(outputFormats("docx", both)).toEqual(["md", "pdf"]);
    const pdf = toggleOutput(both, "document", false);
    expect(outputFormats("md", pdf)).toEqual(["pdf"]);
  });

  it("keep at least one box checked", () => {
    expect(toggleOutput(DEFAULT_OUTPUTS, "document", false)).toEqual(DEFAULT_OUTPUTS);
    const pdf = { document: false, pdf: true };
    expect(toggleOutput(pdf, "pdf", false)).toEqual(pdf);
  });
});

describe("profile preselection", () => {
  const installed = ["corp", "default", "memo"];

  it("takes the profile the document names", () => {
    expect(preselectProfile("corp", "memo", installed)).toEqual({ profile: "corp", missing: null });
  });

  it("falls back to the Settings default, then to default", () => {
    expect(preselectProfile(null, "memo", installed)).toEqual({ profile: "memo", missing: null });
    expect(preselectProfile(null, null, installed)).toEqual({ profile: "default", missing: null });
    expect(preselectProfile(null, "gone", installed)).toEqual({ profile: "default", missing: null });
  });

  it("reports a named profile that is not installed", () => {
    expect(preselectProfile("gone", "memo", installed)).toEqual({ profile: "memo", missing: "gone" });
    expect(preselectProfile("gone", null, installed)).toEqual({ profile: "default", missing: "gone" });
  });
});

describe("output folder", () => {
  const next = ["/docs/Spec-V1.2.docx", "/docs/Spec-V1.2.pdf"];

  it("keeps the files next to the input without a Settings folder", () => {
    expect(inFolder(next, null)).toEqual(next);
  });

  it("moves the files into the Settings folder with the names ops computes", () => {
    expect(inFolder(next, "/out")).toEqual(["/out/Spec-V1.2.docx", "/out/Spec-V1.2.pdf"]);
    expect(inFolder(["C:\\docs\\a.md"], "D:\\out\\")).toEqual(["D:\\out\\a.md"]);
  });

  it("joins with the separator of the folder", () => {
    expect(joinPath("/out/", "a.pdf")).toBe("/out/a.pdf");
    expect(joinPath("D:\\out", "a.pdf")).toBe("D:\\out\\a.pdf");
    expect(joinPath("D:/out", "a.pdf")).toBe("D:/out/a.pdf");
  });
});

describe("result files", () => {
  const converted = (extra: Partial<Converted>): Converted => ({
    output: "/docs/a.md",
    images: [],
    review: null,
    profile: "default",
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
});

function field(key: string, extra: Partial<FormField> = {}): FormField {
  return { key, required: false, value: null, format: null, default: null, options: [], ...extra };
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
});
