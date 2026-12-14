import { describe, expect, it } from "vitest";

import { clockTime, listFormat, monthYearUtc, numericDate, pluralRules, relativeTime } from "./intl";

describe("the Intl formatters", () => {
  it("are made once per locale", () => {
    expect(pluralRules("fr")).toBe(pluralRules("fr"));
    expect(listFormat("fr")).toBe(listFormat("fr"));
    expect(relativeTime("en")).toBe(relativeTime("en"));
    expect(pluralRules("fr")).not.toBe(pluralRules("en"));
  });

  it("format as the locale writes", () => {
    expect(listFormat("en").format(["Word", "PDF"])).toBe("Word and PDF");
    expect(pluralRules("fr").select(1)).toBe("one");
    expect(relativeTime("en").format(0, "second")).toBe("now");
  });

  it("keep the date formatters per locale and format as before", () => {
    expect(numericDate("fr")).toBe(numericDate("fr"));
    expect(monthYearUtc("en")).toBe(monthYearUtc("en"));
    expect(numericDate("fr").format(new Date(2026, 10, 12))).toBe(new Date(2026, 10, 12).toLocaleDateString("fr", { day: "2-digit", month: "2-digit", year: "numeric" }));
    const when = new Date(2026, 10, 12, 14, 32);
    expect(clockTime("fr").format(when)).toBe(when.toLocaleTimeString("fr", { hour: "2-digit", minute: "2-digit" }));
    expect(monthYearUtc("en").format(new Date(Date.UTC(2026, 10, 1)))).toBe("November 2026");
  });
});
