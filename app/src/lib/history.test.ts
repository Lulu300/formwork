import { describe, expect, it } from "vitest";

import type * as api from "./api";
import { reconvertRequest } from "./history.svelte";

const converted: api.Conversion = {
  input: "/work/report.md",
  time: 0,
  profile: "corp",
  lang: "en",
  formats: ["docx", "pdf"],
  output: "/out/Report-V1.docx",
  pdf: "/out/Report-V1.pdf",
  review: null,
  status: "modified",
  existing: [],
};

const settings = (change: Partial<api.Settings>) => ({ pdf_engine: null, on_existing: "fail", ...change }) as api.Settings;

describe("converting again", () => {
  it("uses the same profile, variant, formats and output", () => {
    expect(reconvertRequest(converted, settings({}))).toEqual({
      input: "/work/report.md",
      profile: "corp",
      lang: "en",
      to: ["docx", "pdf"],
      output: "/out/Report-V1.docx",
      pdf_engine: undefined,
      on_existing: undefined,
    });
  });

  it("follows the existing-file setting and the PDF engine of the settings", () => {
    const request = reconvertRequest(converted, settings({ on_existing: "keep_both", pdf_engine: "libreoffice" }));
    expect(request.on_existing).toBe("keep_both");
    expect(request.pdf_engine).toBe("libreoffice");
  });
});
