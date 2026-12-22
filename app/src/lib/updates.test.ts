import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import * as api from "./api/app";
import { DEFAULT_SETTINGS } from "./settings.svelte";
import {
  START_DELAY_MS,
  checkAtStart,
  checkNow,
  downloadedShare,
  installUpdate,
  noteAtStart,
  updates,
} from "./updates.svelte";

vi.mock("./api/app", async (original) => ({
  ...(await original<typeof import("./api/app")>()),
  checkUpdate: vi.fn(),
  installUpdate: vi.fn(),
  updateNote: vi.fn(),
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
    Object.assign(updates, { offer: null, installing: false, step: null, failure: null, note: null });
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

  it("follows the download, then the install, and clears the progress when done", async () => {
    updates.offer = newer;
    const seen: (number | null | "install")[] = [];
    vi.mocked(api.installUpdate).mockImplementation(async (onStep) => {
      for (const step of [
        { step: "download", received: 0, total: 200 },
        { step: "download", received: 100, total: 200 },
        { step: "install" },
      ] as api.InstallStep[]) {
        onStep(step);
        expect(updates.installing).toBe(true);
        seen.push(updates.step?.step === "install" ? "install" : downloadedShare(updates.step));
      }
      throw { kind: "other", message: "bad signature" };
    });
    await installUpdate();
    expect(seen).toEqual([0, 0.5, "install"]);
    expect(updates.step).toBeNull();
    expect(updates.failure).toEqual({ kind: "other", message: "bad signature" });
  });

  it("shows a moving bar while the size is unknown", () => {
    expect(downloadedShare(null)).toBeNull();
    expect(downloadedShare({ step: "download", received: 10, total: null })).toBeNull();
    expect(downloadedShare({ step: "download", received: 10, total: 0 })).toBeNull();
    expect(downloadedShare({ step: "download", received: 30, total: 20 })).toBe(1);
    expect(downloadedShare({ step: "install" })).toBeNull();
  });

  it("asks once at start whether this start follows an update", async () => {
    const note = { version: "4.8.0", previous: null };
    vi.mocked(api.updateNote).mockResolvedValueOnce(note);
    await noteAtStart();
    expect(updates.note).toEqual(note);
    vi.mocked(api.updateNote).mockRejectedValueOnce("no window");
    await noteAtStart();
    expect(updates.note).toBeNull();
  });
});
