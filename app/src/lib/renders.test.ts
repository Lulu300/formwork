import { beforeEach, describe, expect, it, vi } from "vitest";

import type { ProfileFamily } from "./api/profile";
import type { Preview } from "./api/profiles";
import type { CommandError } from "./api/results";
import * as profilesApi from "./api/profiles";
import * as settingsApi from "./api/settings";
import {
  loadPreview,
  previewOf,
  profileList,
  refreshPreviews,
  refreshProfiles,
  reloadProfiles,
  renderInBackground,
  renderOf,
  renders,
  retryRender,
} from "./profiles.svelte";
import { appSettings } from "./settings.svelte";

vi.mock("./api/profiles", async (original) => ({
  ...(await original<typeof import("./api/profiles")>()),
  renderPreview: vi.fn(),
  listProfiles: vi.fn(),
  isInstalled: vi.fn(),
  profilePreviews: vi.fn(),
}));
vi.mock("./api/settings", async (original) => ({
  ...(await original<typeof import("./api/settings")>()),
  settings: vi.fn(),
}));

const failure: CommandError = {
  message: "No table of contents",
  summary: "No table of contents",
  detail: "after-toc",
  kind: "other",
  subject: null,
};

/** Renders the variant with `start`, which fails, and waits for the failure. */
async function failWith(start: (id: string, lang: string) => void) {
  start("corp", "en");
  await vi.waitFor(() => expect(renderOf("corp", "en")?.status).toBe("failed"));
  return renderOf("corp", "en");
}

describe("a preview render that fails again", () => {
  beforeEach(() => {
    renders.clear();
    vi.mocked(profilesApi.renderPreview).mockReset().mockRejectedValue(failure);
  });

  it("says it failed the same way after a retry", async () => {
    await failWith(renderInBackground);
    expect(await failWith(retryRender)).toMatchObject({ again: true });
  });

  it("starts afresh after any other render, e.g. a template replace", async () => {
    await failWith(renderInBackground);
    expect(await failWith(renderInBackground)).toMatchObject({ again: false });
  });

  it("clears failed render entries when profiles reload while keeping running ones", async () => {
    await failWith(renderInBackground);
    renders.set("busy/en", { status: "running" });
    vi.mocked(profilesApi.listProfiles).mockResolvedValue({ value: [], warnings: [] });
    vi.mocked(profilesApi.isInstalled).mockResolvedValue(false);
    await reloadProfiles();
    expect(renderOf("corp", "en")).toBeUndefined();
    expect(renderOf("busy", "en")).toEqual({ status: "running" });
  });
});

describe("changes made outside the app", () => {
  const family = (id: string, name = id): ProfileFamily => ({ id, name, default_lang: "en", variants: {} });
  const preview = (file: string): Preview => ({ lang: "en", pages: 1, engine: "word", date: "", files: [file] });
  const listed = (...profiles: ProfileFamily[]) =>
    vi.mocked(profilesApi.listProfiles).mockResolvedValue({ value: profiles, warnings: [] });

  beforeEach(async () => {
    vi.mocked(profilesApi.isInstalled).mockResolvedValue(false);
    vi.mocked(profilesApi.profilePreviews).mockReset().mockResolvedValue({ value: preview("old.png"), warnings: [] });
    listed(family("corp"), family("memo"));
    await reloadProfiles();
    await Promise.all([loadPreview("corp", "en"), loadPreview("memo", "en")]);
    vi.mocked(profilesApi.profilePreviews).mockClear().mockResolvedValue({ value: preview("new.png"), warnings: [] });
  });

  it("reads again the previews of the profiles changed elsewhere only, in place", async () => {
    listed(family("corp", "Corp 2"), family("memo"));
    await refreshProfiles();
    expect(profileList.profiles[0].name).toBe("Corp 2");
    expect(previewOf("corp", "en")?.files).toEqual(["new.png"]);
    expect(previewOf("memo", "en")?.files).toEqual(["old.png"]);
    expect(profilesApi.profilePreviews).toHaveBeenCalledTimes(1);
  });

  it("leaves the profile list as it is when a read finds nothing new", async () => {
    const before = profileList.profiles;
    listed(family("corp"), family("memo"));
    await refreshProfiles();
    expect(profileList.profiles).toBe(before);
    expect(profilesApi.profilePreviews).not.toHaveBeenCalled();
  });

  it("reads again the previews an event names, even when the profile data is the same", async () => {
    await refreshPreviews({ previews: [{ id: "memo", lang: null }] });
    expect(previewOf("memo", "en")?.files).toEqual(["new.png"]);
    expect(previewOf("corp", "en")?.files).toEqual(["old.png"]);
  });

  it("drops a removed profile and lets the default profile fall back as at load", async () => {
    appSettings.settings.default_profile = "memo";
    vi.mocked(settingsApi.settings).mockResolvedValue({
      ...appSettings,
      settings: { ...appSettings.settings, default_profile: null },
      missing_profile: "memo",
    });
    listed(family("corp"));
    await refreshProfiles(["memo"]);
    expect(profileList.profiles.map((profile) => profile.id)).toEqual(["corp"]);
    expect(previewOf("memo", "en")).toBeUndefined();
    expect(appSettings.settings.default_profile).toBeNull();
    expect(appSettings.missing_profile).toBe("memo");
  });
});
