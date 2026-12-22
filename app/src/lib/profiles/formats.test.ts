import { describe, expect, it } from "vitest";

import { formatKind, FREE_TEXT, fromLdml, toLdml } from "./formats";
import { toFields, toRows } from "./rows";

describe("free-text dates", () => {
  it("keep a free-text field a date row and store an empty format", () => {
    const [row] = toRows({ applicable: { target: "text:JJ/MM/AAAA", format: "" } });
    expect(row.format).toBe(FREE_TEXT);
    expect(formatKind(row)).toBe("date");
    expect(toFields([row])).toEqual({ fields: { applicable: { target: "text:JJ/MM/AAAA", format: "" } } });
    // Switching back to a date format, or to none, is an ordinary format.
    expect(toFields([{ ...row, format: "dd/MM/yyyy" }])).toEqual({
      fields: { applicable: { target: "text:JJ/MM/AAAA", format: "dd/MM/yyyy" } },
    });
    expect(toFields([{ ...row, format: "" }])).toEqual({ fields: { applicable: { target: "text:JJ/MM/AAAA" } } });
  });

  it("have no date default: free text is not a date", () => {
    const [row] = toRows({ due: { target: "text:[DUE]", format: "", default: { date: "conversion" } } });
    expect(toFields([row])).toEqual({ fields: { due: { target: "text:[DUE]", format: "" } } });
  });
});

describe("date format letters", () => {
  it("turn French letters into LDML and back", () => {
    const pairs = [
      ["JJ/MM/AAAA", "dd/MM/yyyy"],
      ["JJJJ J MMMM AAAA", "EEEE d MMMM yyyy"],
      ["J MMM AA", "d MMM yy"],
      ["AAAA-MM-JJ", "yyyy-MM-dd"],
      ["MM/AA", "MM/yy"],
    ];
    for (const [french, ldml] of pairs) {
      expect(toLdml(french)).toBe(ldml);
      expect(fromLdml(ldml)).toBe(french);
    }
  });

  it("copy other characters", () => {
    expect(toLdml("le J/MM, AAAA !")).toBe("le d/MM, yyyy !");
  });
});
