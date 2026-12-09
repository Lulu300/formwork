import { describe, expect, it } from "vitest";

import { formatNumber, parseNumber, stepped } from "./number";

describe("decimal numbers", () => {
  it("show with the decimal sign of the UI language, at most two decimals", () => {
    expect(formatNumber(1.25, "fr")).toBe("1,25");
    expect(formatNumber(1.25, "en")).toBe("1.25");
    expect(formatNumber(1000.5, "fr")).toBe("1000,5");
    expect(formatNumber(0.123, "en")).toBe("0.12");
  });

  it("read with a comma or a point, else not at all", () => {
    expect(parseNumber("1,25")).toBe(1.25);
    expect(parseNumber(" 1.5 ")).toBe(1.5);
    expect(parseNumber(",5")).toBe(0.5);
    expect(parseNumber("1 cm")).toBeNull();
    expect(parseNumber("1,2,3")).toBeNull();
    expect(parseNumber("")).toBeNull();
  });

  it("step within their range, without floating-point noise", () => {
    expect(stepped(1.1, 1, 0.05, 0, 5)).toBe(1.15);
    expect(stepped(0.02, -1, 0.05, 0, 5)).toBe(0);
    expect(stepped(4.98, 1, 0.05, 0, 5)).toBe(5);
  });
});
