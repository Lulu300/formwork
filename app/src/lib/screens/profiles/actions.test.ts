import { save } from "@tauri-apps/plugin-dialog";
import { beforeEach, describe, expect, it, vi } from "vitest";

import * as api from "$lib/api";
import { reloadProfiles } from "$lib/profiles.svelte";
import { toasts } from "$lib/ui/toasts.svelte";
import { checkTemplateNow, deleteProfile, newMarkdownDocument } from "./actions";
import { ProfileEditor } from "./profile-editor.svelte";

vi.mock("$lib/profiles.svelte", async (original) => ({
  ...(await original<typeof import("$lib/profiles.svelte")>()),
  reloadProfiles: vi.fn(),
  findProfile: () => structuredClone(installed),
}));

/** An installed profile with one French variant and a field "version" labelled "Version". Acme is made up. */
const installed = {
  id: "acme",
  name: "Acme report",
  default_lang: "fr",
  variants: {
    fr: { template: "templates/fr.docx", body: { start: "marker" }, fields: { version: { target: "cc:version", label: "Version" } }, options: {} },
  },
} as unknown as api.ProfileFamily;

vi.mock("@tauri-apps/plugin-dialog", () => ({ save: vi.fn() }));
vi.mock("$lib/api", async (original) => ({
  ...(await original<typeof import("$lib/api")>()),
  newDocument: vi.fn(),
  revealPath: vi.fn(),
  removeProfile: vi.fn(),
  acceptTemplate: vi.fn(),
  checkTemplate: vi.fn(),
  pendingTemplates: vi.fn(),
  restoreTemplate: vi.fn(),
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

describe("checking a template on demand", () => {
  const problem: api.CheckProblem = { id: "TPL-20", message: "field version writes nowhere", location: null, fix: { kind: "field", key: "version" } };
  const check = (pending: boolean): api.TemplateCheck => ({ problems: [problem], matched: [], preview: true, pending });

  beforeEach(() => {
    toasts.current = null;
    for (const call of [api.acceptTemplate, api.checkTemplate, api.pendingTemplates, api.restoreTemplate]) {
      vi.mocked(call).mockReset();
    }
    vi.mocked(reloadProfiles).mockReset().mockResolvedValue();
  });

  it("tpl_23 shows the result of the stored template with the fields named by their labels", async () => {
    vi.mocked(api.checkTemplate).mockResolvedValue(check(false));
    const editor = new ProfileEditor("acme");
    await checkTemplateNow(editor, "fr");
    expect(api.checkTemplate).toHaveBeenCalledWith("acme", "fr");
    expect(editor.checked?.lang).toBe("fr");
    expect(editor.checked?.check.problems).toEqual([problem]);
    // Nothing was replaced: no previous template to go back to.
    expect(editor.checked?.check.pending).toBe(false);
    expect(editor.checked?.undoable).toBe(false);
  });

  it("tpl_23 checks again in place, keeping what the check of the same language showed", async () => {
    vi.mocked(api.checkTemplate).mockResolvedValue(check(true));
    const editor = new ProfileEditor("acme");
    await checkTemplateNow(editor, "fr");
    const shown = editor.checked;
    vi.mocked(api.checkTemplate).mockResolvedValue({ ...check(true), problems: [] });
    await checkTemplateNow(editor, "fr");
    expect(editor.checked).toEqual({ ...shown, check: { ...check(true), problems: [] } });
  });

  it("tpl_23 accepts or restores a template whose replace is still pending", async () => {
    vi.mocked(api.pendingTemplates).mockResolvedValue([]);
    vi.mocked(api.checkTemplate).mockResolvedValue(check(true));
    const editor = new ProfileEditor("acme");
    await checkTemplateNow(editor, "fr");
    await editor.acceptTemplate();
    expect(api.acceptTemplate).toHaveBeenCalledWith("acme", "fr");
    expect(editor.checked).toBeNull();

    await checkTemplateNow(editor, "fr");
    vi.mocked(api.restoreTemplate).mockResolvedValue({ value: structuredClone(installed), warnings: [] });
    await editor.restoreTemplate();
    expect(api.restoreTemplate).toHaveBeenCalledWith("acme", "fr");
  });

  it("checks nothing for a profile not installed yet, and rejects with the command error on failure", async () => {
    await checkTemplateNow(new ProfileEditor(null), "fr");
    expect(api.checkTemplate).not.toHaveBeenCalled();
    vi.mocked(api.checkTemplate).mockRejectedValue({ message: "no template" });
    const editor = new ProfileEditor("acme");
    await expect(checkTemplateNow(editor, "fr")).rejects.toMatchObject({ message: "no template" });
    expect(editor.checked).toBeNull();
  });
});
