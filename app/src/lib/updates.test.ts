import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import * as api from "./api";
import { DEFAULT_SETTINGS } from "./settings.svelte";
import { START_DELAY_MS, checkAtStart, checkNow, installUpdate, updates } from "./updates.svelte";

vi.mock("./api", async (original) => ({
  ...(await original<typeof import("./api")>()),
  checkUpdate: vi.fn(),
  installUpdate: vi.fn(),
}));

const newer: api.UpdateOffer = {
  version: "4.6.1",
  notes_url: "https://github.com/Lulu300/formwork/releases/tag/v4.6.1",
  installs: true,
};

describe("the update check", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.mocked(api.checkUpdate).mockReset();
    vi.mocked(api.installUpdate).mockReset();
    Object.assign(updates, { offer: null, installing: false, failure: null });
  });
  afterEach(() => vi.useRealTimers());

  it("makes no request at all when the setting is off", async () => {
    expect(checkAtStart({ ...DEFAULT_SETTINGS, check_updates: false })).toBe(false);
    await vi.runAllTimersAsync();
    expect(api.checkUpdate).not.toHaveBeenCalled();
  });

  it("checks once, a few seconds after start, when the setting is on (the default)", async () => {
    vi.mocked(api.checkUpdate).mockResolvedValue(newer);
    expect(checkAtStart(DEFAULT_SETTINGS)).toBe(true);
    await vi.advanceTimersByTimeAsync(START_DELAY_MS - 1);
    expect(api.checkUpdate).not.toHaveBeenCalled();
    await vi.runAllTimersAsync();
    expect(api.checkUpdate).toHaveBeenCalledTimes(1);
    expect(updates.offer).toEqual(newer);
  });

  it("stays silent and does not retry when the check at start fails", async () => {
    vi.mocked(api.checkUpdate).mockRejectedValue({ kind: "other", message: "offline" });
    checkAtStart(DEFAULT_SETTINGS);
    await vi.runAllTimersAsync();
    expect(api.checkUpdate).toHaveBeenCalledTimes(1);
    expect(updates.offer).toBeNull();
    expect(updates.failure).toBeNull();
  });

  it("lets Check report a failure and an up-to-date version", async () => {
    vi.mocked(api.checkUpdate).mockRejectedValueOnce({ kind: "other", message: "offline" });
    await expect(checkNow()).rejects.toEqual({ kind: "other", message: "offline" });
    vi.mocked(api.checkUpdate).mockResolvedValueOnce(null);
    await expect(checkNow()).resolves.toBeNull();
    expect(updates.offer).toBeNull();
  });

  it("keeps a refused install in the banner", async () => {
    updates.offer = newer;
    vi.mocked(api.installUpdate).mockRejectedValue({ kind: "permission", message: "denied" });
    await installUpdate();
    expect(updates.failure).toEqual({ kind: "permission", message: "denied" });
    expect(updates.installing).toBe(false);
    expect(updates.offer).toEqual(newer);
  });
});
