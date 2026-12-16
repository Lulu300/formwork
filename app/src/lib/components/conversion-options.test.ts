import { render } from "svelte/server";
import { describe, expect, it } from "vitest";

import { NO_CHOICES } from "$lib/convert";
import ConversionOptions from "./ConversionOptions.svelte";

/** The options area, with the defaults of a profile that has typography off and no formulas. */
const page = (props: Record<string, unknown> = {}) =>
  render(ConversionOptions, {
    props: {
      choices: { ...NO_CHOICES },
      markdown: true,
      pdf: true,
      engines: ["auto", "word", "libreoffice"],
      engineDefault: "LibreOffice",
      profile: { layoutOff: false, typographyOff: true, math: false, mermaid: true },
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
    expect(page({ choices: { ...NO_CHOICES, layoutOff: true, math: "on" } })).toContain("2 changed");
  });

  it("shows the profile's values as the default of each choice, and the engine's default", () => {
    const body = page({ open: true });
    expect(body).toContain("Default (LibreOffice)");
    expect(body).toContain("Profile: on"); // layout rules, typography rules is "off" below
    expect(body).toContain("Profile: off"); // typography off and formulas off in the profile
    expect(body).toContain("Formulas");
    expect(body).toContain("Mermaid diagrams");
    expect(body).toContain("Output name");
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
