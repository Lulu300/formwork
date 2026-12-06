import { describe, expect, it } from "vitest";

import { listFormat, pluralRules, relativeTime } from "./intl";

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
});
