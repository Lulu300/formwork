import { describe, expect, it } from "vitest";

import { isMac, resolveTheme, snapScale, zoom, zoomShortcut } from "./appearance";

describe("theme", () => {
  it("is the one chosen, whatever the OS", () => {
    for (const systemDark of [false, true]) {
      expect(resolveTheme("light", "oled", systemDark)).toBe("light");
      expect(resolveTheme("dark", "oled", systemDark)).toBe("dark");
      expect(resolveTheme("oled", "dark", systemDark)).toBe("oled");
    }
  });

  it("follows the OS in automatic mode, with the dark variant chosen", () => {
    expect(resolveTheme("auto", "dark", false)).toBe("light");
    expect(resolveTheme("auto", "oled", false)).toBe("light");
    expect(resolveTheme("auto", "dark", true)).toBe("dark");
    expect(resolveTheme("auto", "oled", true)).toBe("oled");
  });
});

describe("interface size", () => {
  it("snaps any value to the nearest step", () => {
    expect(snapScale(100)).toBe(100);
    expect(snapScale(94)).toBe(90);
    expect(snapScale(116)).toBe(120);
    expect(snapScale(500)).toBe(120);
    expect(snapScale(0)).toBe(90);
    expect(snapScale(Number.NaN)).toBe(100);
  });

  it("steps up and down, and stops at the ends", () => {
    expect(zoom(100, "in")).toBe(110);
    expect(zoom(110, "in")).toBe(120);
    expect(zoom(120, "in")).toBe(120);
    expect(zoom(100, "out")).toBe(90);
    expect(zoom(90, "out")).toBe(90);
    expect(zoom(120, "reset")).toBe(100);
    expect(zoom(105, "in")).toBe(110);
  });
});

describe("interface size shortcuts", () => {
  const press = (key: string, mods: Partial<{ metaKey: boolean; ctrlKey: boolean; altKey: boolean }>) => ({
    key,
    metaKey: false,
    ctrlKey: false,
    altKey: false,
    ...mods,
  });

  it("use ⌘ on macOS", () => {
    expect(zoomShortcut(press("+", { metaKey: true }), true)).toBe("in");
    expect(zoomShortcut(press("=", { metaKey: true }), true)).toBe("in");
    expect(zoomShortcut(press("-", { metaKey: true }), true)).toBe("out");
    expect(zoomShortcut(press("_", { metaKey: true }), true)).toBe("out");
    expect(zoomShortcut(press("0", { metaKey: true }), true)).toBe("reset");
    expect(zoomShortcut(press("+", { ctrlKey: true }), true)).toBeNull();
  });

  it("use Ctrl on Windows and Linux", () => {
    expect(zoomShortcut(press("+", { ctrlKey: true }), false)).toBe("in");
    expect(zoomShortcut(press("-", { ctrlKey: true }), false)).toBe("out");
    expect(zoomShortcut(press("0", { ctrlKey: true }), false)).toBe("reset");
    expect(zoomShortcut(press("+", { metaKey: true }), false)).toBeNull();
  });

  it("ignore other keys and modifiers", () => {
    expect(zoomShortcut(press("+", {}), true)).toBeNull();
    expect(zoomShortcut(press("a", { metaKey: true }), true)).toBeNull();
    expect(zoomShortcut(press("0", { metaKey: true, altKey: true }), true)).toBeNull();
  });

  it("know macOS from its user agent", () => {
    expect(isMac("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15")).toBe(true);
    expect(isMac("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Edg/120")).toBe(false);
    expect(isMac("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15")).toBe(false);
  });
});
