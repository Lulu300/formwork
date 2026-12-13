import { save } from "@tauri-apps/plugin-dialog";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as api from "$lib/api";
import { reloadProfiles } from "$lib/profiles.svelte";
import { toasts } from "$lib/ui/toasts.svelte";
import { deleteProfile, newMarkdownDocument } from "./actions";

vi.mock("$lib/profiles.svelte", async (original) => ({
  ...(await original<typeof import("$lib/profiles.svelte")>()),
  reloadProfiles: vi.fn(),
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({ save: vi.fn() }));
vi.mock("$lib/api", async (original) => ({
  ...(await original<typeof import("$lib/api")>()),
  newDocument: vi.fn(),
  revealPath: vi.fn(),
  removeProfile: vi.fn(),
}));

describe("a new Markdown document", () => {
  beforeEach(() => {
    toasts.current = null;
    vi.mocked(save).mockReset();
    vi.mocked(api.newDocument).mockReset();
    vi.mocked(api.revealPath).mockReset().mockResolvedValue();
  });

  it("is saved where the user says, then offers its folder", async () => {
    vi.mocked(save).mockResolvedValue("/docs/note.md");
    vi.mocked(api.newDocument).mockResolvedValue({ value: "/docs/note.md", warnings: [] });
    await newMarkdownDocument("acme-note", "fr");
    expect(vi.mocked(save).mock.calls[0][0]).toMatchObject({ defaultPath: "acme-note-fr.md" });
    expect(api.newDocument).toHaveBeenCalledWith("acme-note", "fr", "/docs/note.md");
    expect(toasts.current?.message).toContain("note.md");
    expect(toasts.current?.detail).toBeUndefined();
    toasts.current?.actions?.[0].run();
    expect(api.revealPath).toHaveBeenCalledWith("/docs/note.md");
  });

  it("opens the save dialog in the folder of the open file", async () => {
    vi.mocked(save).mockResolvedValue(null);
    await newMarkdownDocument("acme-note", "fr", "/docs/notes");
    expect(vi.mocked(save).mock.calls[0][0]).toMatchObject({ defaultPath: "/docs/notes/acme-note-fr.md" });
    await newMarkdownDocument("acme-note", "fr", "C:\\Docs");
    expect(vi.mocked(save).mock.calls[1][0]).toMatchObject({ defaultPath: "C:\\Docs\\acme-note-fr.md" });
  });

  it("lists the warnings, and writes nothing when the dialog is cancelled", async () => {
    vi.mocked(save).mockResolvedValue("/docs/note.md");
    const warning = { id: "PRF-03", message: "no de variant", location: null };
    vi.mocked(api.newDocument).mockResolvedValue({ value: "/docs/note.md", warnings: [warning] });
    await newMarkdownDocument("acme-note", "de");
    expect(toasts.current?.detail).toBe("PRF-03: no de variant");

    vi.mocked(save).mockResolvedValue(null);
    vi.mocked(api.newDocument).mockClear();
    await newMarkdownDocument("acme-note", "fr");
    expect(api.newDocument).not.toHaveBeenCalled();
  });
});

describe("deleting a profile", () => {
  const family = { id: "acme", name: "Acme" } as api.ProfileFamily;

  beforeEach(() => {
    toasts.current = null;
    vi.mocked(api.removeProfile).mockReset();
    vi.mocked(reloadProfiles).mockReset().mockResolvedValue();
  });

  it("removes it, reloads the list, then says so", async () => {
    vi.mocked(api.removeProfile).mockResolvedValue(undefined as never);
    await deleteProfile(family);
    expect(api.removeProfile).toHaveBeenCalledWith("acme");
    expect(reloadProfiles).toHaveBeenCalled();
    expect(toasts.current?.message).toContain("Acme");
  });

  it("keeps the list and says nothing when the removal fails", async () => {
    vi.mocked(api.removeProfile).mockRejectedValue(new Error("busy"));
    await expect(deleteProfile(family)).rejects.toThrow("busy");
    expect(reloadProfiles).not.toHaveBeenCalled();
    expect(toasts.current).toBeNull();
  });
});
