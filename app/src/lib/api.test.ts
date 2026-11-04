import { describe, expect, it } from "vitest";

import { commandError } from "./api";

describe("command errors", () => {
  it("keeps the kind and subject of a rejected command", () => {
    const rejected = {
      message: "/docs/a.docx already exists",
      kind: "output_exists",
      subject: "/docs/a.docx",
    };
    expect(commandError(rejected)).toEqual(rejected);
  });

  it("reads any other error as kind other", () => {
    expect(commandError(new Error("boom"))).toEqual({ message: "boom", kind: "other", subject: null });
    expect(commandError("lost")).toEqual({ message: "lost", kind: "other", subject: null });
  });
});
