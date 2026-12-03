import { describe, expect, it } from "vitest";

import { menuPlacement } from "./menu";

describe("menuPlacement", () => {
  it("opens below when the menu fits there", () => {
    expect(menuPlacement({ top: 100, bottom: 130 }, 200, 600)).toEqual({ up: false, maxHeight: null });
  });

  it("opens above when the room below is short and the room above larger", () => {
    expect(menuPlacement({ top: 400, bottom: 430 }, 300, 600)).toEqual({ up: true, maxHeight: null });
  });

  it("stays inside the window when neither side has room", () => {
    expect(menuPlacement({ top: 250, bottom: 280 }, 500, 600)).toEqual({ up: false, maxHeight: 312 });
    expect(menuPlacement({ top: 350, bottom: 380 }, 500, 600)).toEqual({ up: true, maxHeight: 342 });
  });
});
