import { beforeEach, describe, expect, it, vi } from "vitest";

import * as api from "./api";
import { reloadProfiles, renderInBackground, renderOf, renders, retryRender } from "./profiles.svelte";

vi.mock("./api", async (original) => ({
  ...(await original<typeof import("./api")>()),
  renderPreview: vi.fn(),
  listProfiles: vi.fn(),
  isInstalled: vi.fn(),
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
