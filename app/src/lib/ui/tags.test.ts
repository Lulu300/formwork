import { describe, expect, it } from "vitest";

import { addTag, moveTag, removeTag } from "./tags";

describe("tag list", () => {
  it("adds a new value at the end, trimmed, once", () => {
    expect(addTag(["a"], " b ")).toEqual(["a", "b"]);
    expect(addTag(["a"], "a")).toEqual(["a"]);
    expect(addTag(["a"], "  ")).toEqual(["a"]);
  });

  it("removes and moves by position, so repeated values stay apart", () => {
    const values = ["Draft", "Final", "Draft"];
    expect(removeTag(values, 2)).toEqual(["Draft", "Final"]);
    expect(removeTag(values, 0)).toEqual(["Final", "Draft"]);
    expect(moveTag(values, 0, 1)).toEqual(["Final", "Draft", "Draft"]);
    expect(moveTag(values, 2, 3)).toBe(values);
  });
});
