import { describe, expect, it } from "vitest";

import { listKey, moveIndex, ROW_HEIGHT, typeahead, WINDOW_AFTER, WINDOW_ROWS, windowRange } from "./listbox";

const all = (count: number) => Array.from({ length: count }, () => true);

describe("moving in a list", () => {
  it("moves with the arrows and stops at the ends", () => {
    expect(moveIndex("ArrowDown", 0, all(3))).toBe(1);
    expect(moveIndex("ArrowDown", 2, all(3))).toBe(2);
    expect(moveIndex("ArrowUp", 1, all(3))).toBe(0);
    expect(moveIndex("ArrowUp", 0, all(3))).toBe(0);
    expect(moveIndex("ArrowDown", -1, all(3))).toBe(0);
    expect(moveIndex("ArrowUp", -1, all(3))).toBe(2);
  });

  it("jumps with Home, End and by pages", () => {
    expect(moveIndex("Home", 5, all(10))).toBe(0);
    expect(moveIndex("End", 0, all(10))).toBe(9);
    expect(moveIndex("PageDown", 1, all(10))).toBe(7);
    expect(moveIndex("PageDown", 7, all(10))).toBe(9);
    expect(moveIndex("PageUp", 8, all(10))).toBe(2);
    expect(moveIndex("PageUp", 3, all(10))).toBe(0);
  });

  it("skips disabled options", () => {
    const enabled = [false, true, false, true, false];
    expect(moveIndex("ArrowDown", 1, enabled)).toBe(3);
    expect(moveIndex("ArrowDown", 3, enabled)).toBe(3);
    expect(moveIndex("Home", 3, enabled)).toBe(1);
    expect(moveIndex("End", 1, enabled)).toBe(3);
    expect(moveIndex("ArrowDown", 1, [false, false])).toBeNull();
  });

  it("ignores other keys", () => {
    expect(moveIndex("a", 0, all(3))).toBeNull();
  });
});

describe("select keyboard", () => {
  const closed = { open: false, active: -1 };

  it("opens on the chosen option with Enter, Space and the arrows", () => {
    for (const key of ["Enter", " ", "ArrowDown", "ArrowUp"]) {
      expect(listKey(closed, key, all(4), 2)).toEqual({ open: true, active: 2, handled: true });
    }
    expect(listKey(closed, "ArrowDown", all(4), -1)).toMatchObject({ open: true, active: 0 });
    expect(listKey(closed, "ArrowUp", all(4), -1)).toMatchObject({ open: true, active: 3 });
    expect(listKey(closed, "End", all(4), 0)).toMatchObject({ open: true, active: 3 });
    expect(listKey(closed, "Escape", all(4), 0)).toEqual({ ...closed, handled: false });
  });

  it("moves, chooses and closes when open", () => {
    const open = { open: true, active: 1 };
    expect(listKey(open, "ArrowDown", all(4), 0)).toEqual({ open: true, active: 2, handled: true });
    expect(listKey(open, "Enter", all(4), 0)).toEqual({ open: false, active: 1, choose: 1, handled: true });
    expect(listKey(open, " ", all(4), 0)).toMatchObject({ open: false, choose: 1 });
    expect(listKey(open, "Escape", all(4), 0)).toEqual({ open: false, active: 1, handled: true });
    // Tab chooses and lets the focus move on.
    expect(listKey(open, "Tab", all(4), 0)).toEqual({ open: false, active: 1, choose: 1, handled: false });
    expect(listKey(open, "x", all(4), 0)).toEqual({ ...open, handled: false });
  });

  it("never chooses a disabled option", () => {
    const enabled = [true, false, true];
    expect(listKey({ open: true, active: 1 }, "Enter", enabled, 0).choose).toBeUndefined();
    expect(listKey({ open: false, active: -1 }, "Enter", enabled, 1)).toMatchObject({ active: 0 });
  });
});

describe("typing in a list", () => {
  const labels = ["Auto", "Microsoft Word", "LibreOffice", "Écran", "Word 2"];

  it("finds the next option starting with the letters typed, ignoring case and accents", () => {
    expect(typeahead(labels, "l", 0, all(5))).toBe(2);
    expect(typeahead(labels, "e", 0, all(5))).toBe(3);
    expect(typeahead(labels, "wor", 0, all(5))).toBe(4);
    expect(typeahead(labels, "z", 0, all(5))).toBeNull();
  });

  it("cycles with the same letter, from the option after the current one", () => {
    const words = ["Word", "Writer", "Web"];
    expect(typeahead(words, "w", 0, all(3))).toBe(1);
    expect(typeahead(words, "ww", 1, all(3))).toBe(2);
    expect(typeahead(words, "www", 2, all(3))).toBe(0);
  });

  it("refines the current option with more letters", () => {
    expect(typeahead(["Word", "Writer"], "wo", 0, all(2))).toBe(0);
    expect(typeahead(["Word", "Writer"], "wr", 0, all(2))).toBe(1);
  });

  it("skips disabled options", () => {
    expect(typeahead(labels, "m", -1, [true, false, true, true, true])).toBeNull();
  });
});

describe("the window of a long list", () => {
  it("draws every row of a list of 50 or fewer", () => {
    expect(windowRange(WINDOW_AFTER, 0)).toEqual({ start: 0, end: WINDOW_AFTER });
    expect(windowRange(3, 500)).toEqual({ start: 0, end: 3 });
  });

  it("draws about 25 rows around the first one in view", () => {
    expect(windowRange(600, 0)).toEqual({ start: 0, end: WINDOW_ROWS });
    const middle = windowRange(600, 300 * ROW_HEIGHT);
    expect(middle.end - middle.start).toBe(WINDOW_ROWS);
    expect(middle.start).toBeLessThanOrEqual(300);
    expect(middle.end).toBeGreaterThan(300 + 6);
  });

  it("stops at the last row, whatever the scroll", () => {
    expect(windowRange(600, 10_000_000)).toEqual({ start: 575, end: 600 });
  });
});
