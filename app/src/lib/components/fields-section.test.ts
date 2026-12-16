import { render } from "svelte/server";
import { describe, expect, it, vi } from "vitest";

import type { FormField } from "$lib/api";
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
