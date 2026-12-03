import { describe, expect, it } from "vitest";

import type * as api from "$lib/api";
import { addedReport, replaceSummary } from "./replace";

const warning = (id: string, message: string): api.Warning => ({ id, message, location: null });

const replaced = (
  lost: string[],
  warnings: api.Warning[] = [],
  matched: api.ReplacedField[] = [],
): api.Output<api.TemplateReport> => ({
  value: {
    found: [{ key: "title", target: "cc:title" }],
    matched,
    lost: lost.map((key) => ({ key, target: `text:${key.toUpperCase()}` })),
    new: {},
  },
  warnings,
});

describe("replace summary", () => {
  it("tpl_20 names the fields the replace disables, by label, in mapping order", () => {
    const summary = replaceSummary("en", replaced(["client", "date"]), { client: "Client", title: "Title" });
    expect(summary).toEqual({ lang: "en", action: "replaced", matched: [], disabled: ["Client", "date"], bodyStart: [] });
  });

  it("tpl_21 keeps the warning of a body start the new template lacks", () => {
    const missing = "the new template of the en variant has no table of contents";
    const summary = replaceSummary("en", replaced([], [warning("TPL-15", "style added"), warning("TPL-21", missing)]), {});
    expect(summary?.bodyStart).toEqual([missing]);
  });

  it("tpl_22 lists the fields matched by position with both places", () => {
    const matched = [{ key: "title", target: "text:TITLE", moved_from: "text:TITRE" }];
    const summary = replaceSummary("en", replaced([], [], matched), { title: "Titre" }, "added");
    expect(summary).toEqual({
      lang: "en",
      action: "added",
      matched: [{ key: "title", label: "Titre", from: "text:TITRE", to: "text:TITLE" }],
      disabled: [],
      bodyStart: [],
    });
  });

  it("says nothing when every field is found and the body start is there", () => {
    expect(replaceSummary("fr", replaced([], [warning("TPL-15", "style added")]), {})).toBeNull();
  });
});

describe("a language added with its own template", () => {
  it("tpl_22 reads the matched and disabled fields from the copied variant", () => {
    const source: Record<string, api.ProfileField> = {
      title: { target: "text:TITRE" },
      version: { target: "text:x.yz" },
      date: { target: "text:JJ/MM/AAAA" },
      status: { target: "text:STATUT", disabled: true },
    };
    const added: Record<string, api.ProfileField> = {
      title: { target: "text:TITLE" },
      version: { target: "text:x.yz" },
      date: { target: "text:JJ/MM/AAAA", disabled: true },
      status: { target: "text:STATUT", disabled: true },
    };
    expect(addedReport(source, added)).toEqual({
      found: [
        { key: "version", target: "text:x.yz" },
        { key: "status", target: "text:STATUT" },
      ],
      matched: [{ key: "title", target: "text:TITLE", moved_from: "text:TITRE" }],
      lost: [{ key: "date", target: "text:JJ/MM/AAAA" }],
      new: {},
    });
  });
});
