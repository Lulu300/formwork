// A new profile in the editor: its start from a Word template, the blank one or a built-in
// theme, its languages and its installation.

import type { FamilyInfo, Profile, ProfileFamily } from "$lib/api/profile";
import type { Output } from "$lib/api/results";
import * as profilesApi from "$lib/api/profiles";
import * as templatesApi from "$lib/api/templates";
import * as themesApi from "$lib/api/themes";
import { installOrAsk } from "$lib/dialogs";
import { fileStem } from "$lib/profiles/files";
import { copyRow, toRows } from "$lib/profiles/rows";
import { findProfile } from "$lib/profiles.svelte";
import { clone, ProfileDraft } from "./editor-draft.svelte";

/** The draft, with what starts and installs a new profile. */
export class NewProfileDraft extends ProfileDraft {
  /** The id of a new profile is being made from its name: Save waits for it. */
  private naming = $state(0);

  /**
   * A new profile can be saved once it has a template (D14) or a theme, and an id: not
   * while the id is being made from the name.
   */
  get canSave(): boolean {
    if (this.missing) return false;
    if (!this.isNew) return true;
    if (this.naming > 0 || !this.family.id.trim()) return false;
    return this.start === "theme" ? this.hasTheme && this.languages.length > 0 : this.template !== null || this.blank;
  }

  // A new profile

  /** Starts a new profile from a template file: its proposed fields, in its language. */
  async chooseTemplate(file: string): Promise<void> {
    const [inspected, lang] = await Promise.all([templatesApi.inspectTemplate(file), templatesApi.templateLanguage(file)]);
    const { id: _id, name: _name, output_name, options, ...variant } = inspected.value;
    this.template = { file, warnings: inspected.warnings };
    this.warnings = inspected.warnings;
    this.blank = false;
    this.start = "word";
    delete this.family.theme;
    this.family.variants = { [lang]: { ...variant, options: options ?? {} } };
    this.family.default_lang = lang;
    if (!this.family.output_name && output_name) this.family.output_name = output_name;
    this.rows = { [lang]: toRows(variant.fields) };
    this.lang = lang;
    if (!this.family.name.trim()) {
      this.family.name = fileStem(file);
      await this.nameChanged();
    }
  }

  /** Starts a new profile from the blank template of the built-in `default` (D14). */
  useBlank(): void {
    const blank = findProfile("default");
    if (!blank) return;
    this.template = null;
    this.warnings = [];
    this.blank = true;
    this.start = "word";
    delete this.family.theme;
    this.family.variants = clone(blank.variants);
    this.family.default_lang = blank.default_lang;
    this.rows = Object.fromEntries(
      Object.entries(blank.variants).map(([lang, variant]) => [lang, toRows(variant.fields)]),
    );
    this.lang = blank.default_lang;
  }

  /**
   * Starts a new profile from the built-in theme `base`, in the languages of a theme
   * draft it replaces, else in `lang`. A Word template drops it (`chooseTemplate`).
   */
  async startFromTheme(base: string, lang: string): Promise<void> {
    if (!this.isNew) return;
    const langs = this.start === "theme" && this.languages.length > 0 ? this.languages : [lang];
    const draft = await themesApi.themeProfileDraft(base, langs);
    this.template = null;
    this.blank = false;
    this.warnings = [];
    this.start = "theme";
    this.family.theme = draft.theme;
    this.family.variants = draft.variants;
    this.family.default_lang = draft.default_lang;
    this.rows = Object.fromEntries(
      Object.entries(draft.variants).map(([code, variant]) => [code, toRows(variant.fields)]),
    );
    this.lang = draft.default_lang;
  }

  /** Gives the theme part the built-in theme `base` to start from; saved with the profile. */
  setBase(base: string): void {
    if (this.family.theme) this.family.theme.base = base;
  }

  /** Adds a language to a new profile started from a theme: a copy of the variant shown. */
  addDraftLanguage(lang: string): void {
    const source = this.family.variants[this.lang];
    if (!this.isNew || !source || lang in this.family.variants) return;
    this.family.variants[lang] = clone(source);
    this.rows[lang] = clone(this.rows[this.lang] ?? []).map(copyRow);
  }

  /** Removes a language from a new profile started from a theme; the last one stays. */
  removeDraftLanguage(lang: string): void {
    if (!this.isNew || this.languages.length < 2) return;
    const { [lang]: _variant, ...variants } = this.family.variants;
    const { [lang]: _rows, ...rows } = this.rows;
    this.family.variants = variants;
    this.rows = rows;
    if (this.family.default_lang === lang) this.family.default_lang = Object.keys(variants)[0];
    if (this.lang === lang) this.lang = this.family.default_lang;
  }

  /** Gives the variant of a new profile another language, e.g. when detection was wrong. */
  setNewLanguage(lang: string): void {
    const from = this.lang;
    if (!this.isNew || lang === from || !(from in this.family.variants)) return;
    const { [from]: variant } = this.family.variants;
    const { [from]: rows } = this.rows;
    this.family.variants = { [lang]: variant };
    this.rows = { [lang]: rows };
    this.family.default_lang = lang;
    this.lang = lang;
  }

  /** The id of a new profile follows its name until the id is typed. */
  async nameChanged(): Promise<void> {
    if (!this.isNew || this.idTyped) return;
    const name = this.family.name;
    this.naming += 1;
    try {
      const id = await profilesApi.slug(name);
      if (!this.idTyped && this.family.name === name) this.family.id = id;
    } finally {
      this.naming -= 1;
    }
  }

  /** Installs a new profile: from its template file, from the blank template, or from a theme, then edited. */
  protected async install(edited: ProfileFamily): Promise<Output<ProfileFamily> | undefined> {
    const id = edited.id.trim();
    if (this.start === "theme") {
      return installOrAsk((force) => themesApi.saveThemeProfile({ ...edited, id }, force));
    }
    if (this.template) {
      const lang = this.lang;
      const { variants, default_lang: _lang, modified: _modified, theme: _theme, organization, kind, ...data } = edited;
      const profile: Profile = { ...data, id, ...variants[lang] };
      const info: FamilyInfo = { organization, kind, lang };
      const file = this.template.file;
      return installOrAsk((force) => profilesApi.saveNewProfile(profile, file, info, force));
    }
    const family = { ...edited, id };
    const saved = await installOrAsk((force) => profilesApi.saveBlankProfile(family, force));
    return saved && { value: saved, warnings: [] };
  }
}
