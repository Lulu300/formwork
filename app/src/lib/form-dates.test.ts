import { beforeEach, describe, expect, it, vi } from "vitest";

import type { FormField } from "./api/documents";
import { dateFormatOf, isoOf, writeDay } from "./form-dates";

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const field = (key: string, extra: Partial<FormField> = {}): FormField => ({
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

describe("date fields", () => {
  it("knows a date field by its format, or by being the date", () => {
    expect(dateFormatOf(field("deadline", { format: "d MMMM yyyy" }))).toBe("d MMMM yyyy");
    expect(dateFormatOf(field("version", { format: "x.yz" }))).toBeNull();
    expect(dateFormatOf(field("title"))).toBeNull();
    expect(dateFormatOf(field("date"))).toBe("yyyy-MM-dd");
    expect(dateFormatOf(field("deadline", { format: "d MMMM yyyy", multiple: true }))).toBeNull();
  });

  it("reads a value that is an ISO day only", () => {
    expect(isoOf("2026-12-13")).toBe("2026-12-13");
    expect(isoOf("13 décembre 2026")).toBeNull();
  });
});

describe("writeDay", () => {
  beforeEach(() => invoke.mockReset());

  it("asks the engine for the day in the field's format and the variant's language", async () => {
    invoke.mockResolvedValueOnce({ value: "1er décembre 2026", warnings: [] });
    expect(await writeDay("2026-12-01", "d MMMM yyyy", "fr")).toBe("1er décembre 2026");
    expect(invoke).toHaveBeenLastCalledWith("date_example", { date: "2026-12-01", format: "d MMMM yyyy", lang: "fr" });
    invoke.mockResolvedValueOnce({ value: "13 December 2026", warnings: [] });
    expect(await writeDay("2026-12-13", "d MMMM yyyy", "en")).toBe("13 December 2026");
  });

  it("keeps ISO days as they are and falls back to the ISO day when the engine fails", async () => {
    expect(await writeDay("2026-12-13", "yyyy-MM-dd", "fr")).toBe("2026-12-13");
    expect(invoke).not.toHaveBeenCalled();
    invoke.mockRejectedValueOnce(new Error("no"));
    expect(await writeDay("2026-12-13", "dd/MM/yyyy", "fr")).toBe("2026-12-13");
  });
});
