import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CopyFeedback } from "./copy.svelte";

describe("CopyFeedback", () => {
  const writeText = vi.fn<(text: string) => Promise<void>>();

  beforeEach(() => {
    vi.useFakeTimers();
    writeText.mockReset().mockResolvedValue(undefined);
    vi.stubGlobal("navigator", { clipboard: { writeText } });
  });

  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("says copied for a moment, counted again from a second click", async () => {
    const feedback = new CopyFeedback();
    expect(await feedback.copyText("formwork --help")).toBe(true);
    expect(writeText).toHaveBeenCalledWith("formwork --help");
    expect(feedback.copied).toBe(true);

    vi.advanceTimersByTime(1500);
    await feedback.copyText("formwork --help");
    vi.advanceTimersByTime(1500);
    expect(feedback.copied).toBe(true);
    vi.advanceTimersByTime(600);
    expect(feedback.copied).toBe(false);
  });

  it("does not say copied when the clipboard refuses", async () => {
    writeText.mockRejectedValue(new Error("denied"));
    const feedback = new CopyFeedback();
    expect(await feedback.copyText("x")).toBe(false);
    expect(feedback.copied).toBe(false);
  });
});
