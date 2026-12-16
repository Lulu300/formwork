import { render } from "svelte/server";
import { describe, expect, it } from "vitest";

import { freshChoices } from "$lib/convert";
import ConversionOptions from "./ConversionOptions.svelte";

/** The options area, with the defaults of a profile that has typography off and no formulas. */
const page = (props: Record<string, unknown> = {}) =>
  render(ConversionOptions, {
    props: {
      choices: freshChoices(),
      markdown: true,
      pdf: true,
      engines: ["auto", "word", "libreoffice"],
      engineDefault: "LibreOffice",
      profile: { layoutOff: false, typographyOff: true, math: { on: false, fromDocument: false }, mermaid: { on: true, fromDocument: false } },
      wrongName: null,
      disabled: false,
      onengine: () => undefined,
      ...props,
    },
  }).body;

describe("options of one conversion (WP-187a)", () => {
  it("is closed by default, so that a user who never opens it sees one line", () => {
    const body = page();
    expect(body).toContain("Options for this conversion");
    expect(body).toContain('aria-expanded="false"');
    expect(body).not.toContain("PDF engine");
    expect(body).not.toContain("changed");
  });

  it("counts what is set while closed", () => {
    expect(page({ choices: { ...freshChoices(), layoutOff: true, math: "on" } })).toContain("2 changed");
  });

  /** The markup of the row of `name`. */
  const row = (body: string, name: string) => body.split('<div class="row').find((part) => part.includes(`>${name}<`)) ?? "";

  it("shows the profile's value as the default of each row", () => {
    const body = page({ open: true });
    expect(row(body, "PDF engine")).toContain("Default (LibreOffice)");
    expect(row(body, "Layout rules")).toContain("Profile default (on)");
    expect(row(body, "Typography rules")).toContain("Profile default (off)");
    expect(row(body, "Formulas")).toContain("Profile default (off)");
    expect(row(body, "Mermaid diagrams")).toContain("Profile default (on)");
    expect(row(body, "Output name")).toContain('placeholder="Default name"');
  });

  it("names the document as the source of a default its front matter sets", () => {
    const profile = { layoutOff: false, typographyOff: false, math: { on: false, fromDocument: true }, mermaid: { on: true, fromDocument: false } };
    const body = page({ open: true, profile });
    expect(row(body, "Formulas")).toContain("Document default (off)");
    expect(row(body, "Mermaid diagrams")).toContain("Profile default (on)");
  });

  it("says at once which extensions fit when the output name has another one", () => {
    expect(page({ open: true })).not.toContain('role="alert"');
    const body = page({ open: true, wrongName: ["docx"], choices: { ...freshChoices(), output: "a.pdf" } });
    expect(row(body, "Output name")).toContain("must end in .docx");
    expect(page({ open: true, wrongName: ["md", "markdown"] })).toContain(".md, .markdown");
  });

  it("shows the Markdown options for a Markdown input only", () => {
    const docx = page({ open: true, markdown: false });
    for (const text of ["Layout rules", "Typography rules", "Formulas", "Mermaid diagrams"]) {
      expect(docx).not.toContain(text);
    }
    expect(docx).toContain("PDF engine");
    expect(docx).toContain("Output name");
  });

  it("offers an engine only while the conversion writes a PDF", () => {
    expect(page({ open: true, pdf: false })).not.toContain("PDF engine");
  });
});
