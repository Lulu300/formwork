import { render } from "svelte/server";
import { describe, expect, it, vi } from "vitest";

import type { FormField } from "$lib/api/documents";
import FieldsSection from "./FieldsSection.svelte";

vi.stubGlobal("document", { documentElement: { lang: "en" } });

const form = (key: string): FormField => ({
  key,
  required: key === "company",
  value: null,
  format: null,
  default: null,
  options: [],
  multiple: false,
  join: "line",
  word: true,
});

/** A title with a copy in the Document properties group, and two plain twins. */
const page = (values: Record<string, string>) =>
  render(FieldsSection, {
    props: {
      input: "/tmp/a.md",
      fields: [form("title"), form("date"), form("issued")],
      properties: [form("title-2"), form("company")],
      copies: { "title-2": "title", issued: "date" },
      labels: { title: "Title", date: "Date", issued: "Issued", "title-2": "Document title", company: "Company" },
      values,
      // Keeps the group open, as a missing required property field does.
      missing: ["company"],
      writeBack: true,
    },
  }).body;

describe("fields that copy another field (WP-184)", () => {
  const body = page({ title: "Live title", date: "1 May", issued: "", "title-2": "", company: "" });

  it("lists the copied property read-only with the source value and the field it follows", () => {
    expect(body).toMatch(/<input[^>]*id="field-title-2"[^>]*readonly[^>]*value="Live title"/);
    expect(body).toContain("Takes its value from the field Title");
    expect(body).toMatch(/id="field-title-2"[^>]*aria-describedby="field-title-2-copy"/);
  });

  it("says under the main field which properties it also fills", () => {
    expect(body).toContain("Also fills: Document title");
  });

  it("shows the second of two plain twins read-only", () => {
    expect(body).toMatch(/<input[^>]*id="field-issued"[^>]*readonly[^>]*value="1 May"/);
    expect(body).toContain("Takes its value from the field Date");
    expect(body).not.toContain("Also fills: Issued");
  });

  it("keeps the other fields editable", () => {
    expect(body).not.toMatch(/<input[^>]*id="field-company"[^>]*readonly/);
    expect(body).not.toMatch(/<input[^>]*id="field-date"[^>]*readonly/);
  });
});

describe("a copy of a multi-value field (WP-188)", () => {
  /** `related` holds several values; its copy `related-2` has no `multiple` flag of its own. */
  const body = render(FieldsSection, {
    props: {
      input: "/tmp/a.md",
      fields: [{ ...form("related"), multiple: true }, form("related-2")],
      copies: { "related-2": "related" },
      labels: { related: "Related", "related-2": "Related copy" },
      values: { related: "A\nB", "related-2": "" },
      missing: [],
      writeBack: true,
    },
  }).body;

  it("shows a multi-line read-only box chosen from the source field's flag", () => {
    expect(body).toMatch(/<textarea[^>]*id="field-related-2"[^>]*readonly/);
    expect(body).toContain("A\nB");
  });

  it("keeps a one-line input for the copy of a single-value field", () => {
    const single = page({ title: "T", date: "D", issued: "", "title-2": "", company: "" });
    expect(single).not.toMatch(/<textarea[^>]*id="field-title-2"/);
  });
});

describe("the Document group (WP-187b)", () => {
  const group = (props: Record<string, unknown>) =>
    render(FieldsSection, {
      props: {
        input: "/tmp/a.md",
        fields: [form("title")],
        labels: { title: "Title" },
        values: { title: "T" },
        missing: [],
        writeBack: true,
        lang: "fr",
        keys: { author: "Ann\nBob", toc: "" },
        history: [
          { version: "1.10", date: "2026-12-02", author: "Ann", changes: null },
          { version: "1.9", date: "2026-12-01", author: null, changes: null },
        ],
        ...props,
      },
    }).body;

  it("shows the newest version, New version and the history editor button", () => {
    const body = group({ withAuthor: true });
    expect(body).toContain("Latest 1.10 · 2 entries");
    expect(body).toContain("New version…");
    expect(body).toContain('aria-label="Edit the whole history"');
  });

  it("lets the authors be set one per line when no field fills them (FMT-06)", () => {
    expect(group({ withAuthor: true })).toMatch(/<textarea[^>]*id="document-author"[^>]*>Ann\nBob<\/textarea>/);
    expect(group({ withAuthor: false })).not.toContain('id="document-author"');
  });

  it("shows the language read-only, the profile's when the document has none", () => {
    expect(group({ documentLang: "fr-FR" })).toMatch(/<input[^>]*id="document-lang"[^>]*readonly[^>]*value="fr-FR"/);
    expect(group({})).toContain("Not set: the profile language (FR)");
  });

  it("has no Document group without keys", () => {
    expect(group({ keys: undefined })).not.toContain("New version…");
  });
});
