import { describe, expect, it } from "vitest";

import type { FormField, HistoryEntry } from "./api/documents";
import type { VersionTable } from "./api/profile";
import {
  afterRefusal,
  compareVersions,
  documentKeys,
  historyColumns,
  historyEntries,
  historyRows,
  keyValues,
  newestEntry,
  nextAuthor,
  readsKey,
  reloadedKeys,
  rowsWithoutVersion,
} from "./document-tools";

const entry = (version: string, author: string | null = null, changes: string | null = null): HistoryEntry => ({
  version,
  date: "2026-12-01",
  author,
  changes,
});

describe("new version (WP-187b)", () => {
  it("compares versions part by part as numbers (FMT-10)", () => {
    expect(compareVersions("1.10", "1.9")).toBe(1);
    expect(compareVersions("2.0", "2")).toBe(0);
    expect(compareVersions("1.02", "1.1")).toBe(1);
  });

  it("starts with the newest entry's author, else the first front matter author", () => {
    // Newest by version, not by row: a table written newest first.
    const history = [entry("1.10", "Bob"), entry("1.9", "Ann")];
    expect(newestEntry(history)?.version).toBe("1.10");
    expect(nextAuthor(history, ["Eve"])).toBe("Bob");
    expect(nextAuthor([entry("1.0")], ["Eve", "Zoe"])).toBe("Eve");
    expect(nextAuthor([], [])).toBe("");
  });
});

describe("history editor (WP-187b, TPL-37)", () => {
  it("shows the keys of the version table, version and date always, every key without a table", () => {
    const table: VersionTable = { header: ["Version", "Notes"], columns: ["version", "changes"], order: "oldest-first" };
    expect(historyColumns(table)).toEqual(["version", "date", "changes"]);
    expect(historyColumns(undefined)).toEqual(["version", "date", "author", "changes"]);
  });

  it("keeps the keys the table does not show, and trims the ones it edits", () => {
    const rows = historyRows([entry("1.0", "Ann", "Draft"), entry("1.1", "Bob")]);
    rows[0].changes = " First draft ";
    rows[0].author = "Changed but hidden";
    rows[1].changes = "";
    const columns = historyColumns({ header: [], columns: ["version", "date", "changes"], order: "oldest-first" });
    expect(historyEntries(rows, columns)).toEqual([
      { version: "1.0", date: "2026-12-01", author: "Ann", changes: "First draft" },
      { version: "1.1", date: "2026-12-01", author: "Bob", changes: null },
    ]);
  });

  it("writes a new row's shown keys, and none it does not show", () => {
    const rows = [{ version: " 1.2 ", date: "2026-12-16", author: "Eve", changes: "New" }];
    expect(historyEntries(rows, ["version", "date", "changes"])).toEqual([
      { version: "1.2", date: "2026-12-16", author: null, changes: "New" },
    ]);
  });

  it("shows the file's new history after a save refused because the file changed (ENC-06)", () => {
    const edited = historyRows([entry("1.0", "Ann", "Edited")]);
    const fresh = { history: [entry("1.0"), entry("1.1", "Bob")], hash: "new" };
    expect(afterRefusal(edited, "old", fresh)).toEqual({ rows: historyRows(fresh.history), from: "new" });
    // Unchanged (a read-only file) or unreadable: the edits stay.
    expect(afterRefusal(edited, "new", fresh)).toEqual({ rows: edited, from: "new" });
    expect(afterRefusal(edited, "old", null)).toEqual({ rows: edited, from: "old" });
  });

  it("names the rows without a version", () => {
    expect(rowsWithoutVersion([...historyRows([entry("1.0")]), { version: " ", date: "", author: "", changes: "" }])).toEqual([1]);
  });
});

describe("keys outside the profile fields (WP-187b, FMT-06)", () => {
  const loaded = documentKeys({ author: ["Ann"], toc: null });

  it("sends only the keys changed from the document, several authors one per line", () => {
    expect(keyValues(loaded, loaded, true)).toEqual({});
    expect(keyValues(loaded, { author: "Ann\n Bob \n\n", toc: "true" }, true)).toEqual({ author: "Ann\nBob", toc: "true" });
    // A field fills the author already.
    expect(keyValues(loaded, { author: "Bob", toc: "" }, false)).toEqual({});
    // Cleared authors go as an empty value, which removes the key; "No" sends false.
    expect(keyValues(loaded, { author: " \n", toc: "false" }, true)).toEqual({ author: "", toc: "false" });
    expect(keyValues(documentKeys({ author: [], toc: null }), { author: "", toc: "" }, true)).toEqual({});
  });

  it("reads toc as a choice and keeps what the user changed when the file changes", () => {
    expect(documentKeys({ author: [], toc: false })).toEqual({ author: "", toc: "false" });
    const fresh = documentKeys({ author: ["Zoe"], toc: true });
    expect(reloadedKeys(loaded, fresh, { author: "Typed", toc: "" })).toEqual({ author: "Typed", toc: "true" });
    expect(reloadedKeys(null, fresh, { author: "Typed", toc: "" })).toEqual(fresh);
  });

  it("knows when a field of the form reads the key, by its key or its source", () => {
    const field = (key: string) => ({ key }) as FormField;
    expect(readsKey([field("author")], undefined, "author")).toBe(true);
    expect(readsKey([field("writer")], { writer: { source: "author" } }, "author")).toBe(true);
    expect(readsKey([field("title")], {}, "author")).toBe(false);
  });
});
