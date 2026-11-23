import { describe, expect, it } from "vitest";

import { middleEllipsis } from "./text";

describe("middleEllipsis", () => {
  it("keeps a text that fits", () => {
    expect(middleEllipsis("report.docx", 20)).toBe("report.docx");
  });

  it("cuts a long name in the middle, keeping its end and extension (D11)", () => {
    const name = "Note de synthèse préparatoire au comité de direction - version 2.docx";
    const short = middleEllipsis(name, 40);
    expect(Array.from(short).length).toBeLessThanOrEqual(40);
    expect(short.startsWith("Note de synthèse")).toBe(true);
    expect(short.endsWith("version 2.docx")).toBe(true);
    expect(short).toContain("…");
  });
});
