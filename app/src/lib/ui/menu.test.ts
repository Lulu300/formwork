import { describe, expect, it } from "vitest";

import { menuPlacement } from "./menu";

/** A window 600 pixels high, with no panel clipping the menu. */
const WINDOW = { top: 0, bottom: 600 };

describe("menuPlacement", () => {
  it("opens below when the menu fits there", () => {
    expect(menuPlacement({ top: 100, bottom: 130 }, 200, WINDOW)).toEqual({ up: false, maxHeight: null });
  });

  it("opens above when the room below is short and the room above larger", () => {
    expect(menuPlacement({ top: 400, bottom: 430 }, 300, WINDOW)).toEqual({ up: true, maxHeight: null });
  });

  it("stays inside the window when neither side has room", () => {
    expect(menuPlacement({ top: 250, bottom: 280 }, 500, WINDOW)).toEqual({ up: false, maxHeight: 312 });
    expect(menuPlacement({ top: 350, bottom: 380 }, 500, WINDOW)).toEqual({ up: true, maxHeight: 342 });
  });

  it("stays inside a scrolling panel whose top is below the window's", () => {
    // A panel from 130 to 600: above the button, 400 - 130 - 8 pixels, not 400 - 8.
    expect(menuPlacement({ top: 400, bottom: 430 }, 500, { top: 130, bottom: 600 })).toEqual({
      up: true,
      maxHeight: 262,
    });
  });
});
