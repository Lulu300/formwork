import { describe, expect, it } from "vitest";

import { toggleChoice } from "./choices";

describe("toggleChoice", () => {
  const options = ["Europe", "Asie", "Afrique"];

  it("ticks in the order of the options and unticks", () => {
    expect(toggleChoice(options, ["Afrique"], "Europe")).toEqual(["Europe", "Afrique"]);
    expect(toggleChoice(options, ["Europe", "Afrique"], "Europe")).toEqual(["Afrique"]);
  });

  it("keeps a value that is no option, after the options", () => {
    expect(toggleChoice(options, ["Océanie"], "Asie")).toEqual(["Asie", "Océanie"]);
  });
});
