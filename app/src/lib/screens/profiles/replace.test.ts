import { describe, expect, it } from "vitest";

import type * as api from "$lib/api";
import { replaceSummary } from "./replace";

const warning = (id: string, message: string): api.Warning => ({ id, message, location: null });

const replaced = (lost: string[], warnings: api.Warning[] = []): api.Output<api.TemplateReport> => ({
  value: {
    found: [{ key: "title", target: "cc:title" }],
    lost: lost.map((key) => ({ key, target: `text:${key.toUpperCase()}` })),
    new: {},
  },
  warnings,
});

describe("replace summary", () => {
  it("tpl_20 names the fields the replace disables, by label, in mapping order", () => {
    const summary = replaceSummary("en", replaced(["client", "date"]), { client: "Client", title: "Title" });
    expect(summary).toEqual({ lang: "en", disabled: ["Client", "date"], bodyStart: [] });
  });

  it("tpl_21 keeps the warning of a body start the new template lacks", () => {
    const missing = "the new template of the en variant has no table of contents";
    const summary = replaceSummary("en", replaced([], [warning("TPL-15", "style added"), warning("TPL-21", missing)]), {});
    expect(summary).toEqual({ lang: "en", disabled: [], bodyStart: [missing] });
  });

  it("says nothing when every field is found and the body start is there", () => {
    expect(replaceSummary("fr", replaced([], [warning("TPL-15", "style added")]), {})).toBeNull();
  });
});
