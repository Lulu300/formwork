import { describe, expect, it } from "vitest";

import type { FormField } from "./api";
import { folderOf, inputFormat, missingFields, outputFormat, prefill } from "./convert";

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
