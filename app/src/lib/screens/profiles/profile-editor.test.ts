import { beforeEach, describe, expect, it, vi } from "vitest";

import type { BakeOutcome, BakeRequest, LayoutKey } from "#lib/api/layout.ts";
import type { ProfileFamily } from "#lib/api/profile.ts";
import type { Warning } from "#lib/api/results.ts";
import type {
  EditedTexts,
  MarkReport,
  PreviewsAfterMark,
  ProfilePlace,
  Replaced,
  ReplacedField,
  TemplateCheck,
} from "#lib/api/templates.ts";
import * as profilesApi from "#lib/api/profiles.ts";
import * as templatesApi from "#lib/api/templates.ts";
import * as themesApi from "#lib/api/themes.ts";
import { renderInBackground } from "#lib/profiles.svelte.ts";
import { alerts, answer } from "#lib/ui/alerts.svelte.ts";
import { toasts } from "#lib/ui/toasts.svelte.ts";
import { bakePlan } from "./bake";
import { ProfileEditor } from "./profile-editor.svelte";

/** An installed profile with one French variant and layout rules. Acme is made up. */
function acme(): ProfileFamily {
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
  } as ProfileFamily;
}

let installed = acme();

vi.mock("#lib/api/profiles.ts", async (original) => ({
  ...(await original<typeof import("#lib/api/profiles.ts")>()),
  saveProfile: vi.fn(),
  listProfiles: vi.fn(async () => ({ value: [], warnings: [] })),
  removeVariant: vi.fn(),
  slug: vi.fn(),
}));
vi.mock("#lib/api/templates.ts", async (original) => ({
  ...(await original<typeof import("#lib/api/templates.ts")>()),
  acceptTemplate: vi.fn(),
  bakeTemplate: vi.fn(),
  checkTemplate: vi.fn(),
  pendingTemplates: vi.fn(),
  restoreTemplate: vi.fn(),
  replaceTemplate: vi.fn(),
  copyTemplate: vi.fn(),
  editTemplateTexts: vi.fn(),
  markTemplate: vi.fn(),
}));
vi.mock("#lib/api/themes.ts", async (original) => ({
  ...(await original<typeof import("#lib/api/themes.ts")>()),
  addThemeVariant: vi.fn(),
  saveThemeProfile: vi.fn(),
  setThemeFile: vi.fn(),
  themeProfileDraft: vi.fn(),
}));

vi.mock("#lib/profiles.svelte.ts", () => ({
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
function dryRun(rules: BakeRequest): BakeOutcome {
  if (rules.layout.enabled === false) {
    return { ...dryRun({ ...rules, layout: {} }), layout: rules.layout, page_numbers: rules.pageNumbers };
  }
  const removed: LayoutKey[] = [];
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
    vi.mocked(templatesApi.bakeTemplate).mockReset();
    vi.mocked(profilesApi.saveProfile).mockReset();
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

    vi.mocked(templatesApi.bakeTemplate).mockResolvedValue({ value: dryRun({ ...reopened.rules, align: [] }), warnings: [] });
    vi.mocked(profilesApi.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    const saved = await editor.save();
    expect(saved).toHaveProperty("saved");
    // One bake, with every rule and both styles, before the profile is saved.
    expect(templatesApi.bakeTemplate).toHaveBeenCalledTimes(1);
    const [id, lang, request, target] = vi.mocked(templatesApi.bakeTemplate).mock.calls[0];
    expect([id, lang, target]).toEqual(["acme", "fr", { install: true }]);
    expect(request.layout).toEqual(acme().variants.fr.layout);
    expect(request.align).toEqual(["Quote", "heading 1"]);
    const family = vi.mocked(profilesApi.saveProfile).mock.calls[0][0];
    expect(family.variants.fr.layout).toBeUndefined();
    expect(editor.bakes).toEqual({});
  });

  it("is dropped with a message when its template is replaced", async () => {
    const editor = new ProfileEditor("acme");
    confirm(editor, []);
    const check: TemplateCheck = { problems: [], matched: [], preview: true, pending: true };
    const report: Replaced = { found: [], matched: [], lost: [], new: {}, check };
    vi.mocked(templatesApi.replaceTemplate).mockResolvedValue({ value: report, warnings: [] });
    await editor.replaceTemplate("fr", "/w/new.docx");
    expect(editor.bakes).toEqual({});
    expect(toasts.current?.message).toContain("FR");
    expect(editor.changes).not.toContainEqual({ kind: "bake", lang: "fr" });
    // The rules the bake had taken out stay in the profile.
    vi.mocked(profilesApi.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    await editor.save();
    expect(templatesApi.bakeTemplate).not.toHaveBeenCalled();
    const family = vi.mocked(profilesApi.saveProfile).mock.calls[0][0];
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

    vi.mocked(templatesApi.bakeTemplate).mockResolvedValue({ value: dryRun({ ...editor.bakeDraft("fr").rules, align: [] }), warnings: [] });
    vi.mocked(profilesApi.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    await editor.save();
    const request = vi.mocked(templatesApi.bakeTemplate).mock.calls[0][2];
    expect(request.layout.enabled).toBe(false);
    expect(request.align).toEqual(["Quote"]);
    const family = vi.mocked(profilesApi.saveProfile).mock.calls[0][0];
    expect(family.variants.fr.layout).toEqual(installed.variants.fr.layout);
  });

  it("is dropped with a message when its language is removed", async () => {
    installed.variants.en = structuredClone(installed.variants.fr);
    const editor = new ProfileEditor("acme");
    confirm(editor, []);
    const left = acme();
    left.variants = { en: installed.variants.en };
    left.default_lang = "en";
    vi.mocked(profilesApi.removeVariant).mockResolvedValue({ value: left, warnings: [] });
    await editor.removeLanguage("fr");
    expect(editor.bakes).toEqual({});
    expect(toasts.current?.message).toContain("FR");
    // Save makes no bake of a language that is gone.
    vi.mocked(profilesApi.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    await editor.save();
    expect(templatesApi.bakeTemplate).not.toHaveBeenCalled();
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
  function draft(langs: string[]): ProfileFamily {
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
    vi.mocked(themesApi.saveThemeProfile).mockReset();
    vi.mocked(profilesApi.saveProfile).mockReset();
    vi.mocked(themesApi.themeProfileDraft).mockImplementation(async (base, langs) => {
      const family = draft(langs);
      family.theme = { base };
      return family;
    });
  });

  it("starts a new profile from a theme and installs it as edited", async () => {
    const editor = new ProfileEditor(null);
    expect(editor.canSave).toBe(false);
    await editor.startFromTheme("paper", "fr");
    expect(editor.parts).toBe("theme");
    expect(editor.wordLanguages).toEqual([]);
    expect(editor.rows.fr.map((row) => row.key)).toEqual(["title", "author"]);
    editor.setBase("memo");
    editor.addDraftLanguage("en");
    editor.family.name = "Acme notes";
    editor.family.id = "acme-notes";
    expect(editor.canSave).toBe(true);

    vi.mocked(themesApi.saveThemeProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    const saved = await editor.save();
    expect(saved).toHaveProperty("saved");
    const [family] = vi.mocked(themesApi.saveThemeProfile).mock.calls[0];
    expect(family.theme).toEqual({ base: "memo" });
    expect(Object.keys(family.variants)).toEqual(["fr", "en"]);
  });

  it("waits for the id made from the name before it can be saved", async () => {
    const editor = new ProfileEditor(null);
    await editor.startFromTheme("paper", "fr");
    let made: (id: string) => void = () => {};
    vi.mocked(profilesApi.slug).mockImplementation(() => new Promise((resolve) => (made = resolve)));
    editor.family.name = "Acme notes";
    const naming = editor.nameChanged();
    expect(editor.canSave).toBe(false);
    made("acme-notes");
    await naming;
    expect(editor.family.id).toBe("acme-notes");
    expect(editor.canSave).toBe(true);
  });

  it("adds a language without a Word template", async () => {
    installed.theme = { base: "report" };
    const editor = new ProfileEditor("acme");
    const added = acme();
    added.theme = { base: "report" };
    added.variants.es = { body: null, fields: {}, options: {} };
    vi.mocked(themesApi.addThemeVariant).mockResolvedValue({ value: added, warnings: [] });
    await editor.addLanguage("es", undefined, {}, true);
    expect(themesApi.addThemeVariant).toHaveBeenCalledWith("acme", "es", "fr");
    expect(editor.family.variants.es.template).toBeUndefined();
    expect(editor.wordLanguages).toEqual(["fr"]);
    expect(editor.parts).toBe("word+theme");
  });

  it("hands the theme preview the theme and the shown variant only", () => {
    installed.theme = { base: "report" };
    installed.variants.es = { body: null, fields: {}, options: {} };
    const editor = new ProfileEditor("acme");
    const before = JSON.stringify(editor.themeDraft("fr"));
    expect(Object.keys(editor.themeDraft("fr")!.variants)).toEqual(["fr"]);
    // Another language and its fields do not reach the preview.
    editor.family.variants.es.options = { math: false };
    editor.rows.es = [];
    expect(JSON.stringify(editor.themeDraft("fr"))).toBe(before);
    editor.family.theme!.accent = "#7A1F3D";
    expect(JSON.stringify(editor.themeDraft("fr"))).not.toBe(before);
    expect(editor.themeDraft("de")).toBeNull();
  });

  it("keeps the look edited when a logo is saved at once", async () => {
    installed.theme = { base: "report" };
    const editor = new ProfileEditor("acme");
    editor.family.theme!.accent = "#7A1F3D";
    const stored = acme();
    stored.theme = { base: "report", logo: "theme/logo.png" };
    vi.mocked(themesApi.setThemeFile).mockResolvedValue({ value: stored, warnings: [] });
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
    vi.mocked(profilesApi.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    await editor.save();
    const [family] = vi.mocked(profilesApi.saveProfile).mock.calls[0];
    expect(family.variants.fr.theme).toEqual({});
  });
});

describe("the check of a replaced template", () => {
  const moved: ReplacedField = { key: "title", target: "text:TITLE", moved_from: "text:TITRE" };
  const check = (pending: boolean): TemplateCheck => ({
    problems: [
      { id: "TPL-20", message: "field version has no place", location: null, fix: { kind: "field", key: "version" } },
    ],
    matched: [moved],
    preview: false,
    pending,
  });

  beforeEach(() => {
    installed = acme();
    installed.variants.fr.fields = { title: { target: "text:TITRE" }, version: { target: "text:VERSION" } };
    toasts.current = null;
    vi.clearAllMocks();
  });

  it("tpl_23 shows the check after a replace, and a match can be undone in it", async () => {
    const editor = new ProfileEditor("acme");
    const report: Replaced = { found: [], matched: [moved], lost: [], new: {}, disabled: [], check: check(true) };
    vi.mocked(templatesApi.replaceTemplate).mockResolvedValue({ value: report, warnings: [] });
    installed.variants.fr.fields = { title: { target: "text:TITLE" }, version: { target: "text:VERSION" } };
    await editor.replaceTemplate("fr", "/w/new.docx", { title: "Titre" });
    expect(editor.checked?.matched).toEqual([{ key: "title", label: "Titre", from: "text:TITRE", to: "text:TITLE" }]);
    expect(editor.checked?.undoable).toBe(true);
    // No preview is made from a template whose test document does not convert.
    expect(renderInBackground).not.toHaveBeenCalled();

    editor.undoMatch("title");
    const title = editor.rows.fr.find((row) => row.key === "title");
    expect([title?.target, title?.state]).toEqual(["text:TITRE", "disabled"]);
    expect(editor.checked?.matched).toEqual([]);
    expect(editor.checked?.check.problems).toHaveLength(1);
  });

  it("tpl_23 leads a fix to its field", () => {
    const editor = new ProfileEditor("acme");
    editor.fix({ kind: "field", key: "version" });
    expect(editor.focus).toEqual({ kind: "field", key: "version" });
  });

  it("tpl_23 shows a pending check on the next visit, keeps the new template, then shows the next language", async () => {
    vi.mocked(templatesApi.pendingTemplates).mockResolvedValueOnce(["fr", "en"]).mockResolvedValueOnce(["en"]);
    vi.mocked(templatesApi.checkTemplate).mockResolvedValue(check(true));
    const editor = new ProfileEditor("acme");
    await editor.loadPending();
    expect(templatesApi.checkTemplate).toHaveBeenCalledWith("acme", "fr");
    // The rows of before the replace are gone with the restart: no Undo.
    expect(editor.checked?.undoable).toBe(false);

    await editor.acceptTemplate();
    expect(templatesApi.acceptTemplate).toHaveBeenCalledWith("acme", "fr");
    expect(toasts.current?.message).toContain("FR");
    // The other pending language shows at once.
    expect(editor.checked?.lang).toBe("en");
  });

  it("tpl_23 goes back to the previous template and its fields", async () => {
    vi.mocked(templatesApi.pendingTemplates).mockResolvedValueOnce(["fr"]).mockResolvedValueOnce([]);
    vi.mocked(templatesApi.checkTemplate).mockResolvedValue(check(true));
    const editor = new ProfileEditor("acme");
    await editor.loadPending();
    const previous = acme();
    previous.variants.fr.fields = { title: { target: "text:TITRE" } };
    vi.mocked(templatesApi.restoreTemplate).mockResolvedValue({ value: previous, warnings: [] });

    await editor.restoreTemplate();
    expect(templatesApi.restoreTemplate).toHaveBeenCalledWith("acme", "fr");
    expect(editor.family.variants.fr.fields).toEqual({ title: { target: "text:TITRE" } });
    expect(editor.rows.fr.map((row) => row.key)).toEqual(["title"]);
    expect(editor.checked).toBeNull();
    expect(toasts.current?.message).toContain("FR");
  });

  it("tpl_36 shows the check of a copy, its untranslated texts apart from the other warnings", async () => {
    const editor = new ProfileEditor("acme");
    const copied: Replaced = { found: [], matched: [], lost: [], new: {}, check: check(true) };
    const untranslated: Warning = { id: "TPL-36", message: "3 fixed texts are the same as in EN", location: null };
    const other: Warning = { id: "TPL-14", message: "styles in another language", location: null };
    vi.mocked(templatesApi.copyTemplate).mockResolvedValue({ value: copied, warnings: [other, untranslated] });
    await editor.copyTemplate("fr", "en");
    expect(templatesApi.copyTemplate).toHaveBeenCalledWith("acme", "fr", "en", false);
    expect(editor.checked?.untranslated).toEqual(untranslated);
    expect(editor.warnings).toEqual([other]);
  });

  it("tpl_35 takes the places a text edit renamed, and keeps the other edits of the draft", async () => {
    installed.variants.fr.fields = { access: { target: "choice:Accès", options: ["Libre", "Limitée"] }, version: { target: "text:VERSION" } };
    const editor = new ProfileEditor("acme");
    editor.family.name = "Edited";
    editor.rows.fr[1].label = "Révision";
    const stored = structuredClone(installed);
    stored.variants.fr.fields.access = { target: "choice:Access", options: ["Libre", "Restricted"] };
    stored.variants.fr.option_aliases = { access: { Limitée: "Restricted" } };
    stored.variants.fr.version_table = { header: ["Version", "Date"], columns: ["version", "date"], order: "oldest-first" };
    const edited: EditedTexts = { changed: ["document:1"], texts: [], profile: stored };
    vi.mocked(templatesApi.editTemplateTexts).mockResolvedValue({ value: edited, warnings: [] });
    await editor.editTemplateTexts("fr", [{ id: "document:1", text: "Access: {checkbox} Libre {checkbox} Restricted" }]);
    const access = editor.rows.fr[0];
    expect([access.target, access.options]).toEqual(["choice:Access", ["Libre", "Restricted"]]);
    expect(editor.rows.fr[1].label).toBe("Révision");
    expect(editor.family.name).toBe("Edited");
    expect(editor.family.variants.fr.option_aliases).toEqual({ access: { Limitée: "Restricted" } });
    expect(editor.family.variants.fr.version_table).toEqual(stored.variants.fr.version_table);
  });

  describe("marking the fields (TPL-28)", () => {
    const report = (previews: PreviewsAfterMark): MarkReport => ({
      lang: "fr",
      marked: ["title"],
      changed: true,
      original_stored: true,
      previews,
    });

    /** The profile as marking leaves it: the title is marked and the original kept. */
    function marked() {
      installed.variants.fr.fields = { title: { target: "cc:formwork:title" }, version: { target: "text:VERSION" } };
      installed.variants.fr.original = "originals/fr.docx";
    }

    it("takes the new place of the marked fields and the original, and keeps the other rows", async () => {
      const editor = new ProfileEditor("acme");
      expect(editor.family.variants.fr.original).toBeUndefined();
      marked();
      vi.mocked(templatesApi.markTemplate).mockResolvedValue({ value: report("kept"), warnings: [] });
      const done = await editor.markTemplate("fr");
      expect(templatesApi.markTemplate).toHaveBeenCalledWith("acme", "fr", false);
      expect(done?.marked).toEqual(["title"]);
      expect(editor.rows.fr.map((row) => [row.key, row.target])).toEqual([
        ["title", "cc:formwork:title"],
        ["version", "text:VERSION"],
      ]);
      expect(editor.family.variants.fr.original).toBe("originals/fr.docx");
      // The previews stay current: nothing is rendered again.
      expect(renderInBackground).not.toHaveBeenCalled();
    });

    it("makes the previews again when marking left them stale", async () => {
      const editor = new ProfileEditor("acme");
      marked();
      vi.mocked(templatesApi.markTemplate).mockResolvedValue({ value: report("stale"), warnings: [] });
      await editor.markTemplate("fr");
      expect(renderInBackground).toHaveBeenCalledWith("acme", "fr");
    });

    it("tpl_29 says why the previews went stale after a save that marked the template again", async () => {
      marked();
      const editor = new ProfileEditor("acme");
      vi.mocked(profilesApi.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
      await editor.save();
      expect(editor.remarked).toEqual([]);
      editor.rows.fr[0].label = "Titre du document";
      await editor.save();
      expect(editor.remarked).toEqual(["fr"]);
      // Nothing renders on its own after a save.
      expect(renderInBackground).not.toHaveBeenCalled();
    });

    it("shows the fields marked by a replace in the check", async () => {
      const editor = new ProfileEditor("acme");
      const replaced: Replaced = { found: [], matched: [], lost: [], new: {}, marked: ["title"], check: check(false) };
      vi.mocked(templatesApi.replaceTemplate).mockResolvedValue({ value: replaced, warnings: [] });
      await editor.replaceTemplate("fr", "/w/new.docx", { title: "Titre" });
      expect(editor.checked?.marked).toEqual(["Titre"]);
    });
  });

  it("tpl_14 turns the one proofing language of a variant on in the draft, and off without the key", async () => {
    const editor = new ProfileEditor("acme");
    vi.mocked(profilesApi.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    editor.setAlignProofing("fr", true);
    expect(editor.changes).toEqual([{ kind: "proofing", lang: "fr" }]);
    await editor.save();
    expect(vi.mocked(profilesApi.saveProfile).mock.calls[0][0].variants.fr.align_proofing).toBe(true);
    editor.setAlignProofing("fr", false);
    expect(editor.family.variants.fr).not.toHaveProperty("align_proofing");
  });

  it("lay_12 stores the unset state for the TOC options and the layout rows set back to 'as the template'", () => {
    const editor = new ProfileEditor("acme");
    editor.setTocBreak("fr", false);
    expect(editor.family.variants.fr.options.page_break_after_toc).toBe(false);
    editor.setTocBreak("fr", true);
    expect(editor.family.variants.fr.options).not.toHaveProperty("page_break_after_toc");
    editor.setTocUpdate("fr", true);
    expect(editor.family.variants.fr.options.toc_update_on_open).toBe(true);
    editor.setTocUpdate("fr", false);
    expect(editor.family.variants.fr.options).not.toHaveProperty("toc_update_on_open");
  });

  it("tpl_40 links a property in the draft, and drops the link once its field is disabled", async () => {
    installed.variants.fr.fields = {
      title: { target: "cc:formwork:title" },
      "title-2": { source: "title", target: "prop:Title" },
    };
    const editor = new ProfileEditor("acme");
    editor.setLinked("fr", "Title", true);
    expect(editor.changes).toEqual([{ kind: "links", lang: "fr" }]);
    expect(editor.edited.variants.fr.linked_properties).toEqual(["Title"]);
    editor.rows.fr[1].state = "disabled";
    expect(editor.edited.variants.fr).not.toHaveProperty("linked_properties");
    editor.rows.fr[1].state = "optional";
    editor.setLinked("fr", "Title", false);
    expect(editor.family.variants.fr).not.toHaveProperty("linked_properties");
  });

  it("tpl_40 saves a link that is on, and unlinks a property under another of its names", async () => {
    installed.variants.fr.fields = {
      author: { target: "cc:formwork:author" },
      "author-2": { source: "author", target: "prop:Author" },
    };
    installed.variants.fr.linked_properties = ["creator"];
    vi.mocked(profilesApi.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    const editor = new ProfileEditor("acme");
    editor.setLinked("fr", "Title", true);
    await editor.save();
    expect(vi.mocked(profilesApi.saveProfile).mock.calls[0][0].variants.fr.linked_properties).toEqual(["creator"]);
    editor.setLinked("fr", "Author", false);
    expect(editor.family.variants.fr).not.toHaveProperty("linked_properties");
  });

  it("tpl_29 splits a field over its places, the new fields following it", () => {
    installed.variants.fr.fields = { signature: { label: "Signature", target: "text:Prénom NOM et rôle" } };
    const editor = new ProfileEditor("acme");
    const place = (occurrence: number) =>
      ({ target: "text:Prénom NOM et rôle", kind: "text", occurrence, used_by: ["signature"] }) as ProfilePlace;
    const [first] = editor.rows.fr;
    expect(editor.split(first.uid, [place(1)], "Signature")).toEqual([]);
    const uids = editor.split(first.uid, [place(1), place(2)], "Signature");
    expect(uids).toHaveLength(2);
    expect(editor.rows.fr.map((row) => [row.key, row.target])).toEqual([
      ["signature", "text:Prénom NOM et rôle#1"],
      ["signature-2", "text:Prénom NOM et rôle#2"],
    ]);
    expect(editor.rows.fr.map((row) => row.uid)).toEqual(uids);
  });

  it("tpl_29 splits a marked field over its controls, each new field addressing its own", () => {
    installed.variants.fr.fields = { signature: { label: "Signature", target: "cc:formwork:signature" } };
    const editor = new ProfileEditor("acme");
    const control = (occurrence: number) =>
      ({ target: `cc:formwork:signature#${occurrence}`, kind: "control", occurrence, used_by: ["signature"] }) as ProfilePlace;
    const [first] = editor.rows.fr;
    editor.split(first.uid, [control(1), control(2)], "Signature");
    expect(editor.rows.fr.map((row) => [row.key, row.target])).toEqual([
      ["signature", "cc:formwork:signature#1"],
      ["signature-2", "cc:formwork:signature#2"],
    ]);
  });
});

describe("a profile changed outside the app", () => {
  /** The installed profile as another process saved it. */
  const elsewhere = (name: string) => ({ ...acme(), name, modified: "2026-12-12T10:00:00Z" });

  beforeEach(() => {
    installed = { ...acme(), modified: "2026-12-11T10:00:00Z" };
    vi.mocked(profilesApi.saveProfile).mockReset();
  });

  it("reloads in place when nothing is unsaved", () => {
    const editor = new ProfileEditor("acme");
    expect(editor.outside(elsewhere("Renamed"))).toBe(false);
    expect(editor.family.name).toBe("Renamed");
    expect(editor.elsewhere).toBeNull();
    // The same profile again is no change.
    expect(editor.outside(elsewhere("Renamed"))).toBe(false);
    expect(editor.elsewhere).toBeNull();
  });

  it("keeps the unsaved changes and offers Reload", () => {
    const editor = new ProfileEditor("acme");
    editor.family.name = "Mine";
    editor.outside(elsewhere("Theirs"));
    expect(editor.family.name).toBe("Mine");
    expect(editor.elsewhere).toBe("changed");
    editor.reload();
    expect(editor.family.name).toBe("Theirs");
    expect(editor.elsewhere).toBeNull();
    expect(editor.dirty).toBe(false);
  });

  it("asks before saving over a newer profile", async () => {
    const editor = new ProfileEditor("acme");
    editor.family.name = "Mine";
    vi.mocked(profilesApi.listProfiles).mockResolvedValue({ value: [elsewhere("Theirs")], warnings: [] });
    vi.mocked(profilesApi.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
    const declined = editor.save();
    await vi.waitFor(() => expect(alerts.current).not.toBeNull());
    answer(false);
    expect(await declined).toBeNull();
    expect(profilesApi.saveProfile).not.toHaveBeenCalled();

    const accepted = editor.save();
    await vi.waitFor(() => expect(alerts.current).not.toBeNull());
    answer(true);
    expect(await accepted).toHaveProperty("saved");
    expect(profilesApi.saveProfile).toHaveBeenCalledTimes(1);
  });

  it("closes a removed profile only when nothing is unsaved", () => {
    const clean = new ProfileEditor("acme");
    expect(clean.outside(undefined)).toBe(true);
    expect(clean.elsewhere).toBe("removed");

    const edited = new ProfileEditor("acme");
    edited.family.name = "Mine";
    expect(edited.outside(undefined)).toBe(false);
    expect(edited.elsewhere).toBe("removed");
    expect(edited.family.name).toBe("Mine");
  });
});

describe("field order and option aliases", () => {
  beforeEach(() => {
    installed = acme();
    installed.variants.fr.fields = {
      title: { target: "cc:formwork:title" },
      access: { target: "choice:Accès", options: ["Libre", "Limitée"] },
      scope: { target: "text:Groupe XXX" },
    };
    installed.variants.fr.option_aliases = { access: { Public: "Libre" } };
    vi.clearAllMocks();
    vi.mocked(profilesApi.listProfiles).mockResolvedValue({ value: [], warnings: [] });
    vi.mocked(profilesApi.saveProfile).mockImplementation(async (family) => ({ value: family, warnings: [] }));
  });

  it("saves the fields in the order the rows were moved to, which the form and the starter follow", async () => {
    const editor = new ProfileEditor("acme");
    const [title, , scope] = editor.rows.fr;
    expect(editor.moveRow(title.uid, -1)).toBe(false);
    expect(editor.moveRow(scope.uid, -1)).toBe(true);
    expect(editor.moveRow(scope.uid, -1)).toBe(true);
    expect(editor.moveRow(scope.uid, -1)).toBe(false);
    expect(editor.changes).toEqual([{ kind: "order", lang: "fr" }]);
    await editor.save();
    const saved = vi.mocked(profilesApi.saveProfile).mock.calls[0][0];
    expect(Object.keys(saved.variants.fr.fields)).toEqual(["scope", "title", "access"]);
  });

  it("tpl_22 adds and removes the aliases of an option, under the key the field is saved with", async () => {
    const editor = new ProfileEditor("acme");
    const access = editor.rows.fr[1];
    editor.addAlias(access, " Restricted ", "Limitée");
    expect(editor.changes).toEqual([{ kind: "field", name: "access", lang: null, parts: ["aliases"] }]);
    editor.removeAlias(access, "Public");
    access.key = "level";
    await editor.save();
    const saved = vi.mocked(profilesApi.saveProfile).mock.calls[0][0];
    expect(saved.variants.fr.option_aliases).toEqual({ level: { Restricted: "Limitée" } });
    editor.removeAlias(editor.rows.fr[1], "Restricted");
    expect(editor.edited.variants.fr).not.toHaveProperty("option_aliases");
  });

  it("tpl_40 saves a property field that reads the cover field's key as the YAML route writes it", async () => {
    installed.variants.fr.fields = { title: { target: "cc:formwork:title" }, "title-2": { target: "prop:Title" } };
    const editor = new ProfileEditor("acme");
    editor.rows.fr[1].source = "title";
    editor.setLinked("fr", "Title", true);
    await editor.save();
    const saved = vi.mocked(profilesApi.saveProfile).mock.calls[0][0];
    expect(saved.variants.fr.fields["title-2"]).toEqual({ source: "title", target: "prop:Title" });
    expect(saved.variants.fr.linked_properties).toEqual(["Title"]);
  });
});

describe("an untouched profile", () => {
  it("saves byte for byte as installed, with every setting of the Advanced tab set", () => {
    installed = {
      id: "acme",
      name: "Acme report",
      default_lang: "fr",
      variants: {
        fr: {
          template: "templates/fr.docx",
          body: { start: "marker" },
          fields: {},
          options: {
            first_h1: "keep",
            strip_heading_numbers: false,
            date_format: "dd/MM/yyyy",
            code_theme: "Solarized (dark)",
            thematic_break: "hidden",
            styles_from_samples: false,
            author_separator: " ; ",
            pdf_engine: "libreoffice",
          },
          version_table: { header: ["Version", "Date", "Suivi"], columns: ["version", "date", "changes"], date_format: "MM/yy", order: "newest-first" },
          styles: { code_block: "Code Block", table: "Table Grid Light" },
          typography: { enabled: false, quotes: "french" },
          theme: { pdf: "default" },
        },
      },
    } as ProfileFamily;
    const editor = new ProfileEditor("acme");
    expect(JSON.stringify(editor.edited)).toBe(JSON.stringify(installed));
    expect(editor.changes).toEqual([]);
    installed = acme();
  });
});
