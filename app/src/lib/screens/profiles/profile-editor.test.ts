import { beforeEach, describe, expect, it, vi } from "vitest";

import * as api from "$lib/api";
import { toasts } from "$lib/ui/toasts.svelte";
import { bakePlan } from "./bake";
import { ProfileEditor } from "./profile-editor.svelte";

/** An installed profile with one French variant and layout rules. Acme is made up. */
function acme(): api.ProfileFamily {
  return {
    id: "acme",
    name: "Acme report",
    default_lang: "fr",
    variants: {
      fr: {
        template: "templates/fr.docx",
        body: { start: "marker" },
        fields: {},
        options: {},
        layout: { headings: { page_break_before: [1], keep_with_next: true }, widow_control: true },
      },
    },
  } as api.ProfileFamily;
}

let installed = acme();

vi.mock("$lib/api", async (original) => ({
  ...(await original<typeof import("$lib/api")>()),
  bakeTemplate: vi.fn(),
  saveProfile: vi.fn(),
  replaceTemplate: vi.fn(),
  removeVariant: vi.fn(),
  addThemeVariant: vi.fn(),
  saveThemeProfile: vi.fn(),
  setThemeFile: vi.fn(),
  themeProfileDraft: vi.fn(),
  slug: vi.fn(),
}));

vi.mock("$lib/profiles.svelte", () => ({
  findProfile: () => structuredClone(installed),
  profileList: { builtInDefault: false },
  profileSaved: vi.fn(),
  reloadProfiles: vi.fn(async () => {}),
  renderInBackground: vi.fn(),
  renderMissingPreviews: vi.fn(async () => {}),
}));

/**
 * The dry run of every rule of the window: the template follows them all once baked, and
 * none while the rules are turned off, as the backend answers.
 */
function dryRun(rules: api.BakeRequest): api.BakeOutcome {
  if (rules.layout.enabled === false) {
    return { ...dryRun({ ...rules, layout: {} }), layout: rules.layout, page_numbers: rules.pageNumbers };
  }
  const removed: api.LayoutKey[] = [];
  if (rules.layout.headings?.page_break_before) removed.push("page_break_before");
  if (rules.layout.headings?.keep_with_next !== undefined) removed.push("keep_with_next");
  if (rules.layout.widow_control !== undefined) removed.push("widow_control");
  return {
    changes: [],
    removed,
    kept: [{ rule: "table_width", reason: "tables" }],
    languages: [],
    layout: {},
    page_numbers: {},
    fields: null,
    output: null,
  };
}

/** What the bake window does on confirm, ticking `align`. */
function confirm(editor: ProfileEditor, align: string[]) {
  const { rules } = editor.bakeDraft("fr");
  const plan = bakePlan(rules, dryRun({ ...rules, align: [] }), [], align);
  editor.bake("fr", plan.request, plan.after);
}

describe("a bake waiting for Save", () => {
  beforeEach(() => {
    installed = acme();
    toasts.current = null;
    vi.mocked(api.bakeTemplate).mockReset();
    vi.mocked(api.saveProfile).mockReset();
  });

  it("keeps its rules and styles when the window is opened and confirmed again", async () => {
    const editor = new ProfileEditor("acme");
    confirm(editor, []);
    // The rules leave the variant, and the editor has a change to save.
    expect(editor.family.variants.fr.layout).toBeUndefined();
    expect(editor.changes).toContainEqual({ kind: "bake", lang: "fr" });

    // Reopened, the window starts from the pending bake.
    const reopened = editor.bakeDraft("fr");
    expect(reopened.rules.layout).toEqual(acme().variants.fr.layout);
    expect(reopened.align).toEqual([]);
    confirm(editor, ["Quote"]);
    expect(editor.bakeDraft("fr").align).toEqual(["Quote"]);
    confirm(editor, ["Quote", "heading 1"]);

    vi.mocked(api.bakeTemplate).mockResolvedValue({ value: dryRun({ ...reopened.rules, align: [] }), warnings: [] });
    vi.mocked(api.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    const saved = await editor.save();
    expect(saved).toHaveProperty("saved");
    // One bake, with every rule and both styles, before the profile is saved.
    expect(api.bakeTemplate).toHaveBeenCalledTimes(1);
    const [id, lang, request, target] = vi.mocked(api.bakeTemplate).mock.calls[0];
    expect([id, lang, target]).toEqual(["acme", "fr", { install: true }]);
    expect(request.layout).toEqual(acme().variants.fr.layout);
    expect(request.align).toEqual(["Quote", "heading 1"]);
    const family = vi.mocked(api.saveProfile).mock.calls[0][0];
    expect(family.variants.fr.layout).toBeUndefined();
    expect(editor.bakes).toEqual({});
  });

  it("is dropped with a message when its template is replaced", async () => {
    const editor = new ProfileEditor("acme");
    confirm(editor, []);
    const report: api.TemplateReport = { found: [], matched: [], lost: [], new: {} };
    vi.mocked(api.replaceTemplate).mockResolvedValue({ value: report, warnings: [] });
    await editor.replaceTemplate("fr", "/w/new.docx");
    expect(editor.bakes).toEqual({});
    expect(toasts.current?.message).toContain("FR");
    expect(editor.changes).not.toContainEqual({ kind: "bake", lang: "fr" });
    // The rules the bake had taken out stay in the profile.
    vi.mocked(api.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    await editor.save();
    expect(api.bakeTemplate).not.toHaveBeenCalled();
    const family = vi.mocked(api.saveProfile).mock.calls[0][0];
    expect(family.variants.fr.layout).toEqual(acme().variants.fr.layout);
  });

  it("aligns a language and bakes no rule while the rules are turned off", async () => {
    installed.variants.fr.layout = { ...acme().variants.fr.layout, enabled: false };
    const editor = new ProfileEditor("acme");
    expect(editor.bakeDraft("fr").rules.layout.enabled).toBe(false);
    confirm(editor, ["Quote"]);
    expect(editor.family.variants.fr.layout).toEqual(installed.variants.fr.layout);
    // Reopened, the rules are still off.
    expect(editor.bakeDraft("fr").rules.layout.enabled).toBe(false);

    vi.mocked(api.bakeTemplate).mockResolvedValue({ value: dryRun({ ...editor.bakeDraft("fr").rules, align: [] }), warnings: [] });
    vi.mocked(api.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    await editor.save();
    const request = vi.mocked(api.bakeTemplate).mock.calls[0][2];
    expect(request.layout.enabled).toBe(false);
    expect(request.align).toEqual(["Quote"]);
    const family = vi.mocked(api.saveProfile).mock.calls[0][0];
    expect(family.variants.fr.layout).toEqual(installed.variants.fr.layout);
  });

  it("is dropped with a message when its language is removed", async () => {
    installed.variants.en = structuredClone(installed.variants.fr);
    const editor = new ProfileEditor("acme");
    confirm(editor, []);
    const left = acme();
    left.variants = { en: installed.variants.en };
    left.default_lang = "en";
    vi.mocked(api.removeVariant).mockResolvedValue({ value: left, warnings: [] });
    await editor.removeLanguage("fr");
    expect(editor.bakes).toEqual({});
    expect(toasts.current?.message).toContain("FR");
    // Save makes no bake of a language that is gone.
    vi.mocked(api.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    await editor.save();
    expect(api.bakeTemplate).not.toHaveBeenCalled();
  });

  it("is dropped, its rules back, when the rules are turned off", () => {
    const editor = new ProfileEditor("acme");
    confirm(editor, []);
    expect(editor.family.variants.fr.layout).toBeUndefined();
    editor.dropBake("fr", "bake.droppedRulesOff");
    expect(editor.bakes).toEqual({});
    expect(editor.family.variants.fr.layout).toEqual(acme().variants.fr.layout);
    expect(toasts.current?.message).toContain("FR");
  });
});

describe("the theme part", () => {
  /** A theme profile draft as the backend makes it, in `langs`. */
  function draft(langs: string[]): api.ProfileFamily {
    const fields = { title: {}, author: {} };
    return {
      id: "formwork-draft",
      name: "",
      default_lang: langs[0],
      theme: { base: "report" },
      variants: Object.fromEntries(langs.map((lang) => [lang, { body: null, fields, options: {} }])),
    };
  }

  beforeEach(() => {
    installed = acme();
    vi.mocked(api.saveThemeProfile).mockReset();
    vi.mocked(api.saveProfile).mockReset();
    vi.mocked(api.themeProfileDraft).mockImplementation(async (base, langs) => {
      const family = draft(langs);
      family.theme = { base };
      return family;
    });
  });

  it("starts a new profile from a theme and installs it as edited", async () => {
    const editor = new ProfileEditor(null);
    expect(editor.canSave).toBe(false);
    await editor.startFrom("theme", "paper", "fr");
    expect(editor.parts).toBe("theme");
    expect(editor.hasWord).toBe(false);
    expect(editor.rows.fr.map((row) => row.key)).toEqual(["title", "author"]);
    editor.setBase("memo");
    editor.addDraftLanguage("en");
    editor.family.name = "Acme notes";
    editor.family.id = "acme-notes";
    expect(editor.canSave).toBe(true);

    vi.mocked(api.saveThemeProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    const saved = await editor.save();
    expect(saved).toHaveProperty("saved");
    const [family] = vi.mocked(api.saveThemeProfile).mock.calls[0];
    expect(family.theme).toEqual({ base: "memo" });
    expect(Object.keys(family.variants)).toEqual(["fr", "en"]);
  });

  it("waits for the id made from the name before it can be saved", async () => {
    const editor = new ProfileEditor(null);
    await editor.startFrom("theme", "paper", "fr");
    let made: (id: string) => void = () => {};
    vi.mocked(api.slug).mockImplementation(() => new Promise((resolve) => (made = resolve)));
    editor.family.name = "Acme notes";
    const naming = editor.nameChanged();
    expect(editor.canSave).toBe(false);
    made("acme-notes");
    await naming;
    expect(editor.family.id).toBe("acme-notes");
    expect(editor.canSave).toBe(true);
  });

  it("goes back to a Word template, without a theme", async () => {
    const editor = new ProfileEditor(null);
    await editor.startFrom("theme", "paper", "fr");
    await editor.startFrom("word", "paper", "fr");
    expect(editor.hasTheme).toBe(false);
    expect(editor.languages).toEqual([]);
    expect(editor.canSave).toBe(false);
  });

  it("adds a language without a Word template", async () => {
    installed.theme = { base: "report" };
    const editor = new ProfileEditor("acme");
    const added = acme();
    added.theme = { base: "report" };
    added.variants.es = { body: null, fields: {}, options: {} };
    vi.mocked(api.addThemeVariant).mockResolvedValue({ value: added, warnings: [] });
    await editor.addLanguage("es", undefined, {}, true);
    expect(api.addThemeVariant).toHaveBeenCalledWith("acme", "es", "fr");
    expect(editor.family.variants.es.template).toBeUndefined();
    expect(editor.wordLanguages).toEqual(["fr"]);
    expect(editor.parts).toBe("word+theme");
  });

  it("keeps the look edited when a logo is saved at once", async () => {
    installed.theme = { base: "report" };
    const editor = new ProfileEditor("acme");
    editor.family.theme!.accent = "#7A1F3D";
    const stored = acme();
    stored.theme = { base: "report", logo: "theme/logo.png" };
    vi.mocked(api.setThemeFile).mockResolvedValue({ value: stored, warnings: [] });
    await editor.setThemeFile("logo", "/w/logo.png");
    expect(editor.family.theme).toEqual({ base: "report", accent: "#7A1F3D", logo: "theme/logo.png" });
    expect(editor.saved.theme).toEqual(stored.theme);
    expect(editor.changes).toEqual([{ kind: "theme" }]);
  });

  it("stores an empty override for a language whose own footer was removed", async () => {
    installed.theme = { base: "report", footer: "Acme" };
    installed.variants.fr.theme = { footer: "Acme France" };
    const editor = new ProfileEditor("acme");
    delete editor.family.variants.fr.theme;
    expect(editor.changes).toEqual([{ kind: "themeText", lang: "fr" }]);
    vi.mocked(api.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    await editor.save();
    const [family] = vi.mocked(api.saveProfile).mock.calls[0];
    expect(family.variants.fr.theme).toEqual({});
  });
});
