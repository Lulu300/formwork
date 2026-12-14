import { describe, expect, it, vi } from "vitest";

import { once } from "./probes";

describe("a session probe", () => {
  it("asks once and answers the same until reset", async () => {
    const load = vi.fn().mockResolvedValueOnce("1.0").mockResolvedValueOnce("2.0");
    const probe = once(load);
    expect(await probe()).toBe("1.0");
    expect(await probe()).toBe("1.0");
    expect(load).toHaveBeenCalledTimes(1);
    probe.reset();
    expect(await probe()).toBe("2.0");
    expect(load).toHaveBeenCalledTimes(2);
  });

  it("does not keep a failure", async () => {
    const load = vi.fn().mockRejectedValueOnce(new Error("down")).mockResolvedValueOnce("up");
    const probe = once(load);
    await expect(probe()).rejects.toThrow("down");
    expect(await probe()).toBe("up");
  });

  it("shares one request between callers that ask together", async () => {
    const load = vi.fn().mockResolvedValue("x");
    const probe = once(load);
    await Promise.all([probe(), probe()]);
    expect(load).toHaveBeenCalledTimes(1);
  });
});
