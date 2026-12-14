import { beforeEach, describe, expect, it, vi } from "vitest";

import * as api from "./api";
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

vi.mock("./api", async (original) => ({
  ...(await original<typeof import("./api")>()),
  renderPreview: vi.fn(),
  listProfiles: vi.fn(),
  isInstalled: vi.fn(),
  profilePreviews: vi.fn(),
  settings: vi.fn(),
}));

const failure: api.CommandError = {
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
    vi.mocked(api.renderPreview).mockReset().mockRejectedValue(failure);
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
    vi.mocked(api.listProfiles).mockResolvedValue({ value: [], warnings: [] });
    vi.mocked(api.isInstalled).mockResolvedValue(false);
    await reloadProfiles();
    expect(renderOf("corp", "en")).toBeUndefined();
    expect(renderOf("busy", "en")).toEqual({ status: "running" });
  });
});

describe("changes made outside the app", () => {
  const family = (id: string, name = id): api.ProfileFamily => ({ id, name, default_lang: "en", variants: {} });
  const preview = (file: string): api.Preview => ({ lang: "en", pages: 1, engine: "word", date: "", files: [file] });
  const listed = (...profiles: api.ProfileFamily[]) =>
    vi.mocked(api.listProfiles).mockResolvedValue({ value: profiles, warnings: [] });

  beforeEach(async () => {
    vi.mocked(api.isInstalled).mockResolvedValue(false);
    vi.mocked(api.profilePreviews).mockReset().mockResolvedValue({ value: preview("old.png"), warnings: [] });
    listed(family("corp"), family("memo"));
    await reloadProfiles();
    await Promise.all([loadPreview("corp", "en"), loadPreview("memo", "en")]);
    vi.mocked(api.profilePreviews).mockClear().mockResolvedValue({ value: preview("new.png"), warnings: [] });
  });

  it("reads again the previews of the profiles changed elsewhere only, in place", async () => {
    listed(family("corp", "Corp 2"), family("memo"));
    await refreshProfiles();
    expect(profileList.profiles[0].name).toBe("Corp 2");
    expect(previewOf("corp", "en")?.files).toEqual(["new.png"]);
    expect(previewOf("memo", "en")?.files).toEqual(["old.png"]);
    expect(api.profilePreviews).toHaveBeenCalledTimes(1);
  });

  it("leaves the profile list as it is when a read finds nothing new", async () => {
    const before = profileList.profiles;
    listed(family("corp"), family("memo"));
    await refreshProfiles();
    expect(profileList.profiles).toBe(before);
    expect(api.profilePreviews).not.toHaveBeenCalled();
  });

  it("reads again the previews an event names, even when the profile data is the same", async () => {
    await refreshPreviews({ previews: [{ id: "memo", lang: null }] });
    expect(previewOf("memo", "en")?.files).toEqual(["new.png"]);
    expect(previewOf("corp", "en")?.files).toEqual(["old.png"]);
  });

  it("drops a removed profile and lets the default profile fall back as at load", async () => {
    appSettings.settings.default_profile = "memo";
    vi.mocked(api.settings).mockResolvedValue({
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
