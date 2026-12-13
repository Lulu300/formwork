import { describe, expect, it } from "vitest";

import { isoDay, monthWeeks, parseDay, shiftDay, weekStartOf } from "./calendar";

describe("calendar", () => {
  it("reads an ISO day and refuses other text or a day that does not exist", () => {
    expect(parseDay("2026-12-13")).toEqual({ year: 2026, month: 11, day: 13 });
    expect(parseDay("13 décembre 2026")).toBeNull();
    expect(parseDay("2026-02-30")).toBeNull();
  });

  it("moves across months and years", () => {
    expect(shiftDay("2026-12-31", 1)).toBe("2027-01-01");
    expect(shiftDay("2026-03-01", -1)).toBe("2026-02-28");
    expect(isoDay(2026, 12, 1)).toBe("2027-01-01");
  });

  it("lays out a month in whole weeks from the first day of the week", () => {
    const monday = monthWeeks(2026, 11, 1);
    expect(monday[0][0]).toBe("2026-11-30");
    expect(monday[0][1]).toBe("2026-12-01");
    expect(monday.every((week) => week.length === 7)).toBe(true);
    expect(monday.at(-1)).toContain("2026-12-31");
    const sunday = monthWeeks(2026, 11, 0);
    expect(sunday[0][0]).toBe("2026-11-29");
  });

  it("starts the week on Sunday in English only", () => {
    expect(weekStartOf("en")).toBe(0);
    expect(weekStartOf("fr")).toBe(1);
  });
});
