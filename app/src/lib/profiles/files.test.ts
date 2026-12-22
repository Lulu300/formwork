import { describe, expect, it } from "vitest";

import type { BundleEntry } from "../api/profiles";
import { importChoices, importCount, renderFailure } from "./files";

describe("import choices", () => {
  const entry = (id: string, status: BundleEntry["status"]): BundleEntry => ({
    id,
    name: id,
    languages: ["fr"],
    parts: "word",
    status,
  });
  const entries = [entry("rapport", "installed"), entry("note", "new"), entry("memo", "installed")];

  it("keep both by default for an installed profile, and nothing for a new one", () => {
    const choices = importChoices(entries, { memo: "replace" });
    expect(choices).toEqual({ rapport: "keep_both", memo: "replace" });
    expect(importCount(entries, choices)).toBe(3);
  });

  it("count the profiles that are not skipped", () => {
    const choices = importChoices(entries, { rapport: "skip" });
    expect(importCount(entries, choices)).toBe(2);
  });
});

describe("render failure", () => {
  it("says a retry failed again only when the error is the same", () => {
    const first = renderFailure("No table of contents", "after-toc");
    expect(first.again).toBe(false);
    expect(renderFailure("No table of contents", "after-toc", first).again).toBe(true);
    expect(renderFailure("No table of contents", "other detail", first).again).toBe(false);
    expect(renderFailure("LibreOffice timed out", undefined, first).again).toBe(false);
  });
});
