import { render } from "svelte/server";
import { describe, expect, it } from "vitest";

import TagInput from "./TagInput.svelte";
import { addTag, focusAfterRemoval, moveTag, removeTag } from "./tags";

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

  it("sends the keyboard to the next tag, the last one, or the input", () => {
    expect(focusAfterRemoval(0, 2)).toBe(0);
    expect(focusAfterRemoval(2, 2)).toBe(1);
    expect(focusAfterRemoval(0, 0)).toBeNull();
  });

  it("shows a repeated value as two tags", () => {
    const { body } = render(TagInput, { props: { values: ["Draft", "Final", "Draft"] } });
    expect(body.match(/class="value[^"]*"/g)).toHaveLength(3);
  });
});
