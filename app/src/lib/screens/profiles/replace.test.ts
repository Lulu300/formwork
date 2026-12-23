import { describe, expect, it } from "vitest";

import type { Output, Warning } from "#lib/api/results.ts";
import type { ReplacedField, TemplateCheck, TemplateReport } from "#lib/api/templates.ts";
import { pendingCheck, replaceSummary } from "./replace";

const warning = (id: string, message: string): Warning => ({ id, message, location: null });

const replaced = (
  lost: string[],
  warnings: Warning[] = [],
  matched: ReplacedField[] = [],
): Output<TemplateReport> => ({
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
    expect(summary).toEqual({ lang: "en", matched: [], disabled: ["Client", "date"], bodyStart: [], marked: [] });
  });

  it("tpl_20 counts the fields a first Word template has no place for", () => {
    const first = { ...replaced([]), value: { ...replaced([]).value, disabled: ["subtitle", "status"] } };
    const summary = replaceSummary("en", first, { subtitle: "Subtitle" });
    expect(summary?.disabled).toEqual(["Subtitle", "status"]);
  });

  it("tpl_21 keeps the warning of a body start the new template lacks", () => {
    const missing = "the new template of the en variant has no table of contents";
    const summary = replaceSummary("en", replaced([], [warning("TPL-15", "style added"), warning("TPL-21", missing)]), {});
    expect(summary?.bodyStart).toEqual([missing]);
  });

  it("tpl_22 lists the fields matched by position with both places", () => {
    const matched = [{ key: "title", target: "text:TITLE", moved_from: "text:TITRE" }];
    const summary = replaceSummary("en", replaced([], [], matched), { title: "Titre" });
    expect(summary).toEqual({
      lang: "en",
      matched: [{ key: "title", label: "Titre", from: "text:TITRE", to: "text:TITLE" }],
      disabled: [],
      bodyStart: [],
      marked: [],
    });
  });

  it("says nothing when every field is found and the body start is there", () => {
    expect(replaceSummary("fr", replaced([], [warning("TPL-15", "style added")]), {})).toBeNull();
  });
});

describe("pending check", () => {
  it("tpl_23 names the matched fields of the check and keeps its problems", () => {
    const check: TemplateCheck = {
      problems: [{ id: "TPL-21", message: "no table of contents", location: null, fix: { kind: "body_start" } }],
      matched: [{ key: "date", target: "cc:date", moved_from: "cc:datum" }],
      preview: false,
      pending: true,
    };
    expect(pendingCheck("en", check, { date: "Date" }, false)).toEqual({
      lang: "en",
      check,
      matched: [{ key: "date", label: "Date", from: "cc:datum", to: "cc:date" }],
      undoable: false,
      marked: [],
      untranslated: null,
    });
  });

  it("tpl_28 names the fields marked in the new copy, by label, and keeps them for the check", () => {
    const marked = { ...replaced([]), value: { ...replaced([]).value, marked: ["title", "date"] } };
    const labels = { title: "Titre" };
    expect(replaceSummary("en", marked, labels)?.marked).toEqual(["Titre", "date"]);
    const check = { problems: [], matched: [], preview: true, pending: true };
    expect(pendingCheck("en", check, labels, true, ["title", "date"]).marked).toEqual(["Titre", "date"]);
  });
});
