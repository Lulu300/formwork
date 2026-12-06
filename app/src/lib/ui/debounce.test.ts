import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { debounced } from "./debounce";

describe("debounced", () => {
  beforeEach(() => vi.useFakeTimers());
  afterEach(() => vi.useRealTimers());

  it("runs once, with the last call, after the pause", () => {
    const run = vi.fn();
    const call = debounced(run, 200);
    call("a");
    vi.advanceTimersByTime(150);
    call("b");
    vi.advanceTimersByTime(150);
    expect(run).not.toHaveBeenCalled();
    vi.advanceTimersByTime(50);
    expect(run).toHaveBeenCalledOnce();
    expect(run).toHaveBeenCalledWith("b");
  });

  it("drops the waiting call when cancelled", () => {
    const run = vi.fn();
    const call = debounced(run, 200);
    call();
    call.cancel();
    vi.advanceTimersByTime(500);
    expect(run).not.toHaveBeenCalled();
  });
});
