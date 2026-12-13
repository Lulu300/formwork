import { render } from "svelte/server";
import { describe, expect, it, vi } from "vitest";

import FieldsSection from "$lib/components/FieldsSection.svelte";
import type { FormField, ProfileField } from "$lib/api";
import { toRows } from "$lib/profiles";
import FieldEditor from "./FieldEditor.svelte";

vi.stubGlobal("document", { documentElement: { lang: "en" } });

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

/** The conversion form for a title and the property fields `properties`. */
function section(properties: FormField[], missing: string[] = []): string {
  const labels = Object.fromEntries(
    [form("title"), ...properties].map((field) => [field.key, field.key]),
  );
  const values = {};
  return render(FieldsSection, {
    props: {
      input: "/x/a.md",
      fields: [form("title")],
      properties,
      labels,
      values,
      missing,
      writeBack: true,
    },
  }).body;
}

/** The open editor of the row `key` of `fields`. */
function editor(fields: Record<string, ProfileField>, key: string): string {
  const row = toRows(fields).find((candidate) => candidate.key === key)!;
  const props = {
    row,
    places: [],
    taken: [],
    labels: {},
    lang: "en",
    word: true,
    onremove: () => {},
  };
  return render(FieldEditor, { props }).body;
}

describe("document properties in the conversion form", () => {
  it("shows the group closed, with how many of its fields are filled", () => {
    const body = section([
      form("company", { default: "ACME" }),
      form("manager"),
    ]);
    expect(body).toContain("Document properties");
    expect(body).toContain("1 of 2 filled");
    expect(body).toContain('aria-expanded="false"');
    expect(body).not.toContain('id="field-company"');
  });

  it("opens the group while a required property field is empty", () => {
    const body = section([form("company", { required: true })], ["company"]);
    expect(body).toContain('id="field-company"');
  });

  it("shows no group without property fields", () => {
    expect(section([])).not.toContain("Document properties");
  });
});

describe("a property field in the profile editor", () => {
  const fields: Record<string, ProfileField> = {
    title: { target: "cc:formwork:title" },
    company: { target: "prop:Company" },
  };

  it("leaves the link to the list of document properties (TPL-40)", () => {
    expect(editor(fields, "company")).not.toContain('role="switch"');
  });

  it("disables a property field instead of deleting it", () => {
    expect(editor(fields, "company")).toContain("cannot be deleted, only disabled");
    expect(editor(fields, "company")).not.toContain("Delete the field");
    expect(editor(fields, "title")).toContain("Delete the field");
  });
});
