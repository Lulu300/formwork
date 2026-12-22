// The state of the profile editor (05-01 to 05-08): the profile being edited, its field
// rows per language, and the actions that change it.
//
// Name, organization, kind, output name, default language, fields, typography, layout, a
// bake of the layout rules into a template (L5) and the look of the theme part are a draft
// until "Save". Adding or removing a language, replacing a template, adding or removing
// the theme part and its files change the installed profile at once, since a new template
// needs its preview made (D11); the draft then takes the new state of the variants and
// keeps its other edits. A new profile starts from a Word template, the blank one or a
// built-in theme (V4-D12).

import type { BakeRequest } from "$lib/api/layout";
import type { FamilyInfo, OptionAliases, Profile, ProfileFamily, ProfileField, Variant } from "$lib/api/profile";
import type { AddedVariant } from "$lib/api/profiles";
import type { Output, Warning } from "$lib/api/results";
import type {
  CheckFix,
  EditedTexts,
  MarkReport,
  ProfilePlace,
  Replaced,
  ReplacedField,
  TemplateReport,
  TextEdit,
} from "$lib/api/templates";
import type { ThemeSlot } from "$lib/api/themes";
import * as profilesApi from "$lib/api/profiles";
import * as resultsApi from "$lib/api/results";
import * as templatesApi from "$lib/api/templates";
import * as themesApi from "$lib/api/themes";
import { installOrAsk } from "$lib/dialogs";
import { confirm } from "$lib/ui/alerts.svelte";
import type { MessageKey } from "$lib/i18n";
import {
  aliasKey,
  aliasOptions,
  associateRow,
  changes,
  copyRow,
  type FieldRow,
  fileStem,
  keptLinks,
  type OptionsMapping,
  rekeyedAliases,
  remarkedLanguages,
  renamedAliases,
  sameProperty,
  splitRow,
  toField,
  toFields,
  toRows,
} from "$lib/profiles";
import {
  findProfile,
  profileList,
  profileSaved,
  reloadProfiles,
  renderInBackground,
  renderMissingPreviews,
} from "$lib/profiles.svelte";
import { fieldLabel, t } from "$lib/i18n/current.svelte";
import { moveTag } from "$lib/ui/tags";
import { showToast } from "$lib/ui/toasts.svelte";
import { familyParts, type Parts } from "$lib/parts";
import { advancedChanges } from "./advanced";
import { type Rules, windowDraft } from "./bake";
import { type EditorChange, layoutChanges } from "./layout";
import { type MatchedField, type PendingCheck, type ReplaceSummary, pendingCheck, replaceSummary } from "./replace";
import { clearedTexts, pruned, themeChanges, withoutTexts } from "./theme";

/** The template file of a profile not installed yet. */
export interface NewTemplate {
  file: string;
  /** What inspecting it found, e.g. TPL-15. */
  warnings: Warning[];
}

/** What a new profile starts from: a Word template (or the blank one), or a built-in theme. */
export type Start = "word" | "theme";

/** Why saving did not happen: a command error, or rows that cannot become fields. */
export type SaveFailure = { message: string } | { key: MessageKey; params: Record<string, string> };

/** A deep copy: `$state.snapshot` already copies plain data, so no second clone. */
const clone = <T>(value: T): T => $state.snapshot(value) as T;

/** The fields of `rows`, by trimmed key; with the same key the last row wins. */
const fieldsOf = (rows: FieldRow[]) => Object.fromEntries(rows.map((row) => [row.key.trim(), toField(row)]));

/** A profile family with no variant yet: the start of a new profile. */
function emptyFamily(): ProfileFamily {
  return { id: "", name: "", default_lang: "", variants: {} };
}

/** The profile editor of an installed profile (`id`) or of a new one (`null`). */
export class ProfileEditor {
  /** The id of the installed profile; `null` until a new profile is saved. */
  readonly id: string | null;
  /** The profile is not listed (any more): there is nothing to edit. */
  readonly missing: boolean = false;
  /** The profile as installed, or as it started for a new one: what changes compare with. */
  saved = $state.raw<ProfileFamily>(emptyFamily());
  /** The edited profile; the fields of each variant are in `rows`. */
  family = $state<ProfileFamily>(emptyFamily());
  /** The field rows of each variant, by language. */
  rows = $state<Record<string, FieldRow[]>>({});
  /** The variant shown in the Fields, Typography and Layout tabs and in the preview. */
  lang = $state("");
  /** The template of a new profile, once chosen. */
  template = $state<NewTemplate | null>(null);
  /** A new profile started from the blank template (D14). */
  blank = $state(false);
  /** The id of a new profile was typed: it stops following the name. */
  idTyped = $state(false);
  /** The id of a new profile is being made from its name: Save waits for it. */
  private naming = $state(0);
  /** Warnings of the last action, in the UI language. */
  warnings = $state<Warning[]>([]);
  /** The bakes confirmed in the Layout tab, by language, made at Save (L5). */
  bakes = $state<Record<string, BakeRequest>>({});
  /** What a new profile starts from. */
  start = $state<Start>("word");
  /**
   * What the last language added with its own template matched at the same position
   * (TPL-22) and disabled (TPL-20), until the user closes its note.
   */
  replaced = $state<ReplaceSummary | null>(null);
  /** The check of the last replaced template, until the user keeps it or goes back (TPL-23). */
  checked = $state<PendingCheck | null>(null);
  /** What a fix of the check asks the sections to show; the section clears it once shown. */
  focus = $state<CheckFix | null>(null);
  /**
   * The languages whose template the last save marked again (TPL-29): their previews went
   * out of date though their pages look the same, which the preview column says.
   */
  remarked = $state<string[]>([]);
  /** The language whose theme words window is open, from a card or Apparence; `null` when closed. */
  wordsFor = $state<string | null>(null);
  /** The language whose "Template texts" window is open, from a card or the check; `null` when closed. */
  textsFor = $state<string | null>(null);
  /** What happened to the profile outside the app since it was read: changed, or removed. */
  elsewhere = $state<"changed" | "removed" | null>(null);
  /** The profile as changed elsewhere, which "Reload" takes. */
  private newer: ProfileFamily | null = null;
  /** The rows of the variant before its last new template, by key: what undoing a match brings back. */
  private beforeTemplate: Record<string, FieldRow> = {};
  /** The option aliases of the variant before its last new template. */
  private aliasesBefore: OptionAliases = {};

  constructor(id: string | null) {
    this.id = id;
    if (id === null) return;
    const installed = findProfile(id);
    if (installed) this.load(installed);
    else this.missing = true;
  }

  /** The profile is new: not installed yet. */
  get isNew(): boolean {
    return this.id === null;
  }

  /** The profile is the built-in `default`, not installed: it cannot be deleted. */
  get builtIn(): boolean {
    return this.id === "default" && profileList.builtInDefault;
  }

  /** The languages of the profile, in order. */
  get languages(): string[] {
    return Object.keys(this.family.variants);
  }

  /** The variant shown. */
  get variant(): Variant | undefined {
    return this.family.variants[this.lang];
  }

  /** What the profile produces: a new one started from a theme has the theme only. */
  get parts(): Parts {
    if (this.isNew && this.start === "theme") return "theme";
    if (this.isNew) return "word";
    return familyParts(this.family);
  }

  /** The profile has a theme part. */
  get hasTheme(): boolean {
    return this.family.theme !== undefined;
  }

  /** The languages that have a Word template, in order. */
  get wordLanguages(): string[] {
    if (this.isNew) return this.start === "word" ? this.languages : [];
    return this.languages.filter((lang) => this.family.variants[lang]?.template);
  }

  /** Where the places of the shown variant come from: an installed profile, or a template file. */
  get placesFrom(): { id: string } | { file: string } | null {
    if (this.id !== null) return { id: this.id };
    if (this.template) return { file: this.template.file };
    return this.blank ? { id: "default" } : null;
  }

  /**
   * The edited profile, each variant with the fields of its rows; blank texts are left
   * out. Rows with the same key: the last wins.
   */
  get edited(): ProfileFamily {
    const family = clone(this.family);
    for (const key of ["organization", "kind", "output_name"] as const) {
      const value = family[key]?.trim();
      if (value) family[key] = value;
      else delete family[key];
    }
    for (const [lang, rows] of Object.entries(this.rows)) {
      const variant = family.variants[lang];
      if (!variant) continue;
      variant.fields = fieldsOf(rows);
      const aliases = renamedAliases(rekeyedAliases(variant.option_aliases ?? {}, rows), rows);
      if (Object.keys(aliases).length > 0) variant.option_aliases = aliases;
      else delete variant.option_aliases;
      // A link whose property field was disabled or retargeted no longer applies.
      const kept = keptLinks(variant.linked_properties ?? [], rows);
      if (kept.length > 0) variant.linked_properties = kept;
      else delete variant.linked_properties;
    }
    if (family.theme) family.theme = pruned(family.theme);
    clearedTexts(this.saved, family);
    return family;
  }

  /**
   * What the theme preview of `lang` renders from: the family data, the theme and the
   * variant `lang` alone with its fields. Other languages and the Word part are left out,
   * so editing them changes nothing here and the preview is not rendered again. `null`
   * without a theme or without that variant.
   */
  themeDraft(lang: string): ProfileFamily | null {
    const { theme, variants, ...rest } = this.family;
    const variant = variants[lang];
    if (!theme || !variant) return null;
    const family: ProfileFamily = {
      ...clone(rest),
      default_lang: lang,
      theme: pruned(clone(theme)),
      variants: { [lang]: { ...clone(variant), fields: fieldsOf(this.rows[lang] ?? []) } },
    };
    clearedTexts(this.saved, family);
    return family;
  }

  /** What differs from the saved profile; a new profile lists nothing. */
  get changes(): EditorChange[] {
    if (this.isNew) return [];
    const edited = this.edited;
    const bakes = Object.keys(this.bakes).map((lang) => ({ kind: "bake" as const, lang }));
    return [
      ...changes(this.saved, edited),
      ...layoutChanges(this.saved, edited),
      ...advancedChanges(this.saved, edited),
      ...themeChanges(this.saved, edited),
      ...bakes,
    ];
  }

  /** Leaving would lose something. */
  get dirty(): boolean {
    if (this.isNew) {
      const started = this.template !== null || this.blank || this.start === "theme";
      return started || this.family.name.trim() !== "";
    }
    return this.changes.length > 0;
  }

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

  /**
   * Follows a change of the installed profile made outside the app: `stored` is the profile
   * as listed now, `undefined` when it was removed. Without unsaved changes the editor
   * reloads in place; with them it keeps them and tells (`elsewhere`) until `reload`.
   * Returns whether the editor can go: the profile is removed and nothing is unsaved.
   */
  outside(stored: ProfileFamily | undefined): boolean {
    if (this.isNew || this.missing) return false;
    if (!stored) {
      this.elsewhere = "removed";
      return !this.dirty;
    }
    if (stored.modified === this.saved.modified && this.elsewhere !== "removed") return false;
    this.newer = clone(stored);
    if (this.dirty) this.elsewhere = "changed";
    else this.reload();
    return false;
  }

  /** Takes the profile as changed elsewhere, dropping the unsaved changes. */
  reload(): void {
    if (this.newer) this.load(this.newer);
    this.newer = null;
    this.elsewhere = null;
  }

  /**
   * Whether saving would replace a newer profile, which the user then confirms; read from
   * the installed profiles, not from the list, which may not have caught up.
   */
  private async replacesNewer(): Promise<boolean> {
    if (this.isNew || this.elsewhere === "removed") return false;
    const listed = await profilesApi.listProfiles().catch(() => undefined);
    const stored = listed?.value.find((profile) => profile.id === this.id);
    return stored !== undefined && stored.modified !== this.saved.modified;
  }

  /** Takes `family` as the saved and edited profile, its rows included. */
  private load(family: ProfileFamily) {
    this.bakes = {};
    this.saved = clone(family);
    this.family = clone(family);
    this.rows = Object.fromEntries(
      Object.entries(family.variants).map(([lang, variant]) => [lang, toRows(variant.fields)]),
    );
    if (!(this.lang in family.variants)) this.lang = family.default_lang;
  }

  /**
   * Takes the installed state of the variants after an action that changed them: added
   * and removed languages, new template paths. The edited family data and the rows of the
   * other variants stay; `rows` replaces those of a variant whose fields the action changed.
   */
  private sync(stored: ProfileFamily, rows: Record<string, FieldRow[]> = {}) {
    const saved = clone(this.saved);
    saved.variants = clone(stored.variants);
    saved.default_lang = stored.default_lang;
    saved.modified = stored.modified;
    this.saved = saved;
    const variants: Record<string, Variant> = {};
    const allRows: Record<string, FieldRow[]> = {};
    for (const [lang, variant] of Object.entries(stored.variants)) {
      const edited = this.family.variants[lang];
      variants[lang] = edited ? { ...edited, template: variant.template, original: variant.original } : clone(variant);
      allRows[lang] = rows[lang] ?? this.rows[lang] ?? toRows(variant.fields);
    }
    this.family.variants = variants;
    this.rows = allRows;
    if (!(this.family.default_lang in variants)) this.family.default_lang = stored.default_lang;
    if (!(this.lang in variants)) this.lang = this.family.default_lang;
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

  // Saving

  /**
   * Saves the profile. A new profile asks before replacing an installed one with the same
   * id. Returns the saved profile, `null` when the user declined, or what went wrong.
   */
  async save(): Promise<{ saved: ProfileFamily } | null | SaveFailure> {
    const edited = this.edited;
    for (const [lang, rows] of Object.entries(this.rows)) {
      const fields = toFields(rows, this.wordLanguages.includes(lang));
      if ("key" in fields) return fields;
    }
    const remarked = this.isNew ? [] : remarkedLanguages(this.saved, edited);
    try {
      if (await this.replacesNewer()) {
        const replace = await confirm({
          title: t("editor.overwriteTitle"),
          message: t("editor.overwriteQuestion"),
          confirmLabel: t("overwrite.confirm"),
        });
        if (!replace) return null;
      }
      const baked = await this.makeBakes();
      const saved = this.isNew ? await this.install(edited) : await profilesApi.saveProfile(edited);
      if (!saved) return null;
      this.warnings = [...baked.warnings, ...saved.warnings];
      this.remarked = remarked;
      profileSaved(saved.value.id);
      await reloadProfiles();
      if (this.isNew && this.start === "word") await renderMissingPreviews(saved.value.id);
      // A baked template needs its preview made again (D11).
      for (const lang of baked.langs) renderInBackground(saved.value.id, lang);
      this.load(saved.value);
      this.elsewhere = null;
      this.newer = null;
      // A fix may have solved a problem of the pending check.
      await this.recheck().catch(() => undefined);
      return { saved: saved.value };
    } catch (e) {
      return { message: resultsApi.commandError(e).message };
    }
  }

  /**
   * Makes the bakes confirmed in the Layout tab, before the profile is saved over them. A
   * bake made leaves the draft, so that a failed save does not make it twice. Returns
   * their warnings and languages.
   */
  private async makeBakes(): Promise<{ warnings: Warning[]; langs: string[] }> {
    const made = { warnings: [] as Warning[], langs: [] as string[] };
    if (this.id === null) return made;
    for (const [lang, request] of Object.entries(this.bakes)) {
      const baked = await templatesApi.bakeTemplate(this.id, lang, request, { install: true });
      made.warnings.push(...baked.warnings);
      made.langs.push(lang);
      const { [lang]: _done, ...rest } = this.bakes;
      this.bakes = rest;
    }
    return made;
  }

  /**
   * The rules and aligned styles a bake window of the variant `lang` starts from: the
   * variant's rules as edited, plus those a pending bake already takes from it (L5).
   */
  bakeDraft(lang: string): { rules: Rules; align: string[] } {
    const variant = this.family.variants[lang];
    const current: Rules = {
      layout: $state.snapshot(variant?.layout) ?? {},
      pageNumbers: $state.snapshot(variant?.page_numbers) ?? {},
    };
    return windowDraft(current, $state.snapshot(this.bakes[lang]) as BakeRequest | undefined);
  }

  /**
   * Drops the pending bake of the variant `lang`, with the message `key` when there was
   * one. The variant gets back the rules the bake had taken out, so they stay in the
   * profile.
   */
  dropBake(lang: string, key: "bake.dropped" | "bake.droppedLanguage" | "bake.droppedRulesOff"): void {
    if (!(lang in this.bakes)) return;
    const { rules } = this.bakeDraft(lang);
    const { [lang]: _dropped, ...rest } = this.bakes;
    this.bakes = rest;
    this.setRules(lang, rules);
    showToast({ message: t(key, { lang: lang.toUpperCase() }) });
  }

  /** Gives the variant `lang` the records of `rules`; a record that sets nothing goes. */
  private setRules(lang: string, rules: Rules): void {
    const variant = this.family.variants[lang];
    if (!variant) return;
    if (Object.keys(rules.layout).length > 0) variant.layout = rules.layout;
    else delete variant.layout;
    if (Object.keys(rules.pageNumbers).length > 0) variant.page_numbers = rules.pageNumbers;
    else delete variant.page_numbers;
  }

  /**
   * Takes a bake of the variant `lang` into the draft (L5): it is made at Save, and the
   * variant's rules become `after`, those the bake leaves in the profile. A bake of a
   * window started from `bakeDraft` holds the pending one, so it replaces it.
   */
  bake(lang: string, request: BakeRequest, after: Rules): void {
    if (!this.family.variants[lang]) return;
    this.bakes = { ...this.bakes, [lang]: request };
    this.setRules(lang, after);
  }

  /** Installs a new profile: from its template file, from the blank template, or from a theme, then edited. */
  private async install(edited: ProfileFamily): Promise<Output<ProfileFamily> | undefined> {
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

  // Languages and templates of an installed profile

  /**
   * Adds a language: a copy of the shown variant as edited, with `template` when given.
   * With a template, its fields are the installed ones, which follow the template (TPL-22,
   * TPL-20), and `replaced` names them by their `labels`. Its preview is made in the
   * background. With `noTemplate`, or from a variant without a Word template, the language
   * has the theme only (V4-D12): its fields are copied as they are. The new language's
   * theme texts and words are not copied: its texts follow the default language until
   * they are translated.
   */
  async addLanguage(
    lang: string,
    template?: string,
    labels: Record<string, string> = {},
    noTemplate = false,
  ): Promise<void> {
    if (this.id === null) return;
    const from = this.lang;
    const source = this.family.variants[from];
    const themeOnly = noTemplate || (template === undefined && !source?.template);
    const before = this.saved.variants[from]?.fields ?? {};
    const added: Output<AddedVariant> = themeOnly
      ? await themesApi.addThemeVariant(this.id, lang, from).then(({ value, warnings }) => ({ value: { family: value }, warnings }))
      : await profilesApi.addVariant(this.id, lang, from, template);
    this.warnings = added.warnings;
    const { family: stored, report } = added.value;
    const fields = stored.variants[lang]?.fields ?? {};
    const rows = report ? toRows(fields) : clone(this.rows[from] ?? []).map(copyRow);
    // Undoing a match gives back the copied field, with none of the aliases the match gave.
    if (report) this.remember(toRows(before), {});
    this.sync(stored, { [lang]: rows });
    const variant = this.family.variants[lang];
    if (variant && source) {
      this.family.variants[lang] = themeOnly
        ? { ...variant, options: clone(source.options), typography: clone(source.typography), theme: withoutTexts(clone(source.theme)) }
        : { ...clone(source), template: variant.template, theme: withoutTexts(clone(source.theme)) };
    }
    this.takeFollowed(stored, lang);
    if (report) this.replaced = replaceSummary(lang, { value: report, warnings: added.warnings }, labels);
    this.lang = lang;
    await reloadProfiles();
    if (!themeOnly) renderInBackground(this.id, lang);
  }

  /** Removes a language from the installed profile. */
  async removeLanguage(lang: string): Promise<void> {
    if (this.id === null) return;
    const removed = await profilesApi.removeVariant(this.id, lang);
    this.dropBake(lang, "bake.droppedLanguage");
    this.warnings = removed.warnings;
    const { [lang]: _gone, ...rows } = this.rows;
    this.rows = rows;
    const { [lang]: _variant, ...variants } = this.family.variants;
    this.family.variants = variants;
    this.sync(removed.value);
    await reloadProfiles();
  }

  /**
   * Gives a variant a new template, after `replaceReport` showed what it changes. The
   * fields found take their new place, the ones matched at the same position their new
   * place, format and options (TPL-22), the lost ones become disabled (D10), and so do
   * those the first Word template of a language has no place for (TPL-20). `checked`
   * holds the check of the new template, its matches named by their `labels`, until the
   * user keeps it or goes back (TPL-23). A bake waiting for Save is dropped; the preview
   * is made again in the background when the check says it can be.
   */
  async replaceTemplate(
    lang: string,
    file: string,
    labels: Record<string, string> = {},
  ): Promise<TemplateReport | undefined> {
    if (this.id === null) {
      await this.chooseTemplate(file);
      return undefined;
    }
    const id = this.id;
    return this.newTemplate(lang, labels, () => templatesApi.replaceTemplate(id, lang, file));
  }

  /**
   * Gives the variant `lang` a copy of the Word template of the language `from` (TPL-36),
   * as `replaceTemplate` gives it a file: the check then also names the texts still in
   * `from`, with the way to translate them.
   */
  async copyTemplate(lang: string, from: string, labels: Record<string, string> = {}): Promise<void> {
    if (this.id === null) return;
    const id = this.id;
    await this.newTemplate(lang, labels, () => templatesApi.copyTemplate(id, lang, from, false));
  }

  /** What `replaceTemplate` and `copyTemplate` share: `install` gives the variant its new template. */
  private async newTemplate(
    lang: string,
    labels: Record<string, string>,
    install: () => Promise<Output<Replaced>>,
  ): Promise<TemplateReport | undefined> {
    if (this.id === null) return undefined;
    const before = this.rows[lang] ?? [];
    this.remember(before, this.family.variants[lang]?.option_aliases);
    const replaced = await install();
    const untranslated = replaced.warnings.find((warning) => warning.id === "TPL-36") ?? null;
    this.warnings = replaced.warnings.filter((warning) => warning !== untranslated);
    // It was made for the old template.
    this.dropBake(lang, "bake.dropped");
    this.replaced = null;
    this.checked = pendingCheck(lang, replaced.value.check, labels, true, replaced.value.marked, untranslated);
    const report = replaced.value;
    await reloadProfiles();
    const stored = findProfile(this.id);
    if (stored) {
      const fields = stored.variants[lang]?.fields ?? {};
      const has = (list: ReplacedField[], key: string | null) => list.find((field) => field.key === key);
      const disabled = (key: string | null) =>
        has(report.lost, key) !== undefined || (key !== null && (report.disabled ?? []).includes(key));
      const rows = before.map((row) => {
        const found = has(report.found, row.origKey);
        const field = row.origKey === null ? undefined : fields[row.origKey];
        if (found) return { ...row, target: found.target };
        if (field && has(report.matched, row.origKey)) return this.matchedRow(row, field);
        return disabled(row.origKey) ? { ...row, state: "disabled" as const } : row;
      });
      this.sync(stored, { [lang]: rows });
      this.takeFollowed(stored, lang);
    }
    if (report.check.preview) renderInBackground(this.id, lang);
    return report;
  }

  /**
   * Marks the fields of the variant `lang` in its template (TPL-28), which the profile saves
   * at once. The rows of the marked fields take their new place; the other edits wait for
   * Save. A render is made again unless the previews stay current. Returns the report.
   */
  async markTemplate(lang: string): Promise<MarkReport | undefined> {
    if (this.id === null) return undefined;
    const marked = await templatesApi.markTemplate(this.id, lang, false);
    this.warnings = marked.warnings;
    await reloadProfiles();
    const stored = findProfile(this.id);
    if (stored) {
      const fields = stored.variants[lang]?.fields ?? {};
      const rows = (this.rows[lang] ?? []).map((row) => {
        const field = row.origKey === null ? undefined : fields[row.origKey];
        return field && marked.value.marked.includes(row.origKey ?? "") ? { ...row, target: field.target ?? row.target } : row;
      });
      this.sync(stored, { [lang]: rows });
    }
    if (marked.value.previews === "stale") renderInBackground(this.id, lang);
    return marked.value;
  }

  /**
   * Writes the fixed texts `edits` into the Word template of the variant `lang`, saved at
   * once like a replace (TPL-31 to TPL-35). A text that names a place of the profile
   * renames it in the same save: the draft takes the fields, option aliases and version
   * table the save changed, and keeps its other edits. Returns what the edit did.
   */
  async editTemplateTexts(lang: string, edits: TextEdit[]): Promise<Output<EditedTexts> | undefined> {
    if (this.id === null) return undefined;
    const edited = await templatesApi.editTemplateTexts(this.id, lang, edits);
    const stored = edited.value.profile;
    const before = this.saved.variants[lang]?.fields ?? {};
    const fields = stored.variants[lang]?.fields ?? {};
    const renamed = (key: string | null) =>
      key !== null && fields[key] !== undefined && JSON.stringify(fields[key]) !== JSON.stringify(before[key]);
    const rows = (this.rows[lang] ?? []).map((row) => (renamed(row.origKey) ? this.matchedRow(row, fields[row.origKey ?? ""]) : row));
    this.sync(stored, { [lang]: rows });
    this.takeFollowed(stored, lang);
    await reloadProfiles();
    return edited;
  }

  // The check of a replaced template (TPL-23)

  /** The label of each field of the variant `lang`, by key: its label, else the usual name of its key. */
  private labelsOf(lang: string): Record<string, string> {
    return Object.fromEntries((this.rows[lang] ?? []).map((row) => [row.key, row.label.trim() || fieldLabel(row.key)]));
  }

  /** Shows the check of a template replaced earlier and not kept yet, e.g. after a restart. */
  async loadPending(): Promise<void> {
    if (this.id === null) return;
    const [lang] = await templatesApi.pendingTemplates(this.id);
    if (lang === undefined || this.checked) return;
    const check = await templatesApi.checkTemplate(this.id, lang);
    this.checked = pendingCheck(lang, check, this.labelsOf(lang), false);
  }

  /** Checks the pending template again, e.g. once a fix is saved. */
  async recheck(): Promise<void> {
    const pending = this.checked;
    if (this.id === null || !pending) return;
    const check = await templatesApi.checkTemplate(this.id, pending.lang);
    if (this.checked === pending) this.checked = { ...pending, check };
  }

  /** Repairs the broken SharePoint part in the checked variant's stored template, then checks it again (TPL-39). */
  async repairProperties(): Promise<void> {
    const pending = this.checked;
    if (this.id === null || !pending) return;
    await templatesApi.repairTemplate(this.id, pending.lang);
    await reloadProfiles();
    await this.recheck();
  }

  /** Keeps the new template: its previous one is deleted. Another language still pending shows next. */
  async acceptTemplate(): Promise<void> {
    const pending = this.checked;
    if (this.id === null || !pending) return;
    await templatesApi.acceptTemplate(this.id, pending.lang);
    this.checked = null;
    showToast({ message: t("check.kept", { lang: pending.lang.toUpperCase() }) });
    await this.loadPending();
  }

  /**
   * Goes back to the previous template of the checked variant: its template, fields and
   * settings come back as installed, and a bake waiting for Save is dropped. The other
   * edits of the draft stay. Another language still pending shows next.
   */
  async restoreTemplate(): Promise<void> {
    const pending = this.checked;
    if (this.id === null || !pending) return;
    const { lang } = pending;
    const restored = await templatesApi.restoreTemplate(this.id, lang);
    this.warnings = restored.warnings;
    this.dropBake(lang, "bake.dropped");
    const variant = restored.value.variants[lang];
    this.sync(restored.value, variant ? { [lang]: toRows(variant.fields) } : {});
    if (variant) this.family.variants[lang] = clone(variant);
    this.checked = null;
    await reloadProfiles();
    showToast({ message: t("check.restored", { lang: lang.toUpperCase() }) });
    await this.loadPending();
  }

  /** Leads to the fix of a problem of the check: its field in the Fields section, or the body start. */
  fix(fix: CheckFix): void {
    if (this.checked) this.lang = this.checked.lang;
    this.focus = fix;
  }

  /**
   * Turns the variant `lang`'s one proofing language on or off (`align_proofing`, TPL-14);
   * saved with the profile. Off removes the key, as the profile stores it.
   */
  setAlignProofing(lang: string, on: boolean): void {
    const variant = this.family.variants[lang];
    if (!variant) return;
    if (on) variant.align_proofing = true;
    else delete variant.align_proofing;
  }

  /**
   * Sets the variant `lang`'s page break after the TOC: `false` writes it off, `true` is "as the
   * template" and removes the key, so Formwork's default (a break) applies; saved with the profile.
   */
  setTocBreak(lang: string, on: boolean): void {
    const variant = this.family.variants[lang];
    if (!variant) return;
    if (on) delete variant.options.page_break_after_toc;
    else variant.options.page_break_after_toc = false;
  }

  /** Turns the variant `lang`'s fill of the TOC page numbers on open on (`true`) or back to unset (FLD-01). */
  setTocUpdate(lang: string, on: boolean): void {
    const variant = this.family.variants[lang];
    if (!variant) return;
    if (on) variant.options.toc_update_on_open = true;
    else delete variant.options.toc_update_on_open;
  }

  /** Links the property `name` of the variant `lang` to its content controls, or unlinks it (TPL-40); saved with the profile. */
  setLinked(lang: string, name: string, on: boolean): void {
    const variant = this.family.variants[lang];
    if (!variant) return;
    const others = (variant.linked_properties ?? []).filter((linked) => !sameProperty(linked, name));
    variant.linked_properties = on ? [...others, name] : others;
    if (variant.linked_properties.length === 0)
      delete variant.linked_properties;
  }

  // The theme part of an installed profile

  /** Adds a theme part that starts from the built-in theme `base`; saved at once. */
  async addTheme(base: string): Promise<void> {
    if (this.id === null) return;
    const added = await themesApi.setTheme(this.id, base);
    this.warnings = added.warnings;
    this.syncTheme(added.value);
    await reloadProfiles();
  }

  /** Removes the theme part and each language's header and footer; saved at once. */
  async removeTheme(): Promise<void> {
    if (this.id === null) return;
    const removed = await themesApi.removeTheme(this.id);
    this.warnings = removed.warnings;
    this.syncTheme(removed.value);
    await reloadProfiles();
  }

  /** Puts a file into the theme part as its logo, custom Typst or CSS, or removes it (`null`); saved at once. */
  async setThemeFile(slot: ThemeSlot, file: string | null): Promise<void> {
    if (this.id === null) return;
    const set = await themesApi.setThemeFile(this.id, slot, file);
    this.warnings = set.warnings;
    this.syncTheme(set.value);
    await reloadProfiles();
  }

  /**
   * Takes the installed theme part after an action that changed it. An added part comes
   * whole; a changed one gives the draft its files and keeps its other edits; a removed
   * one takes every language's header and footer with it.
   */
  private syncTheme(stored: ProfileFamily): void {
    const saved = clone(this.saved);
    saved.modified = stored.modified;
    if (stored.theme) saved.theme = stored.theme;
    else delete saved.theme;
    if (!stored.theme) {
      delete this.family.theme;
      for (const variant of [...Object.values(this.family.variants), ...Object.values(saved.variants)]) {
        delete variant.theme;
      }
    } else if (!this.family.theme) {
      this.family.theme = clone(stored.theme);
    } else {
      this.family.theme.logo = stored.theme.logo;
      this.family.theme.custom = stored.theme.custom;
    }
    this.saved = saved;
  }

  /** `row` as the installed `field` it was matched to: its place, format, options and default, with its key, label and state. */
  private matchedRow(row: FieldRow, field: ProfileField): FieldRow {
    const [installed] = toRows({ [row.origKey ?? row.key]: field });
    return installed ? { ...installed, uid: row.uid, key: row.key, label: row.label, state: row.state } : row;
  }

  /** Keeps the rows and option aliases of a variant before a new template, for undoing a match. */
  private remember(rows: FieldRow[], aliases: OptionAliases | undefined) {
    this.beforeTemplate = Object.fromEntries(
      rows.filter((row) => row.origKey !== null).map((row) => [row.origKey, clone(row)]),
    );
    this.aliasesBefore = clone(aliases ?? {});
  }

  /** The draft variant `lang` takes what a new template changed in the installed one: its option aliases and version table. */
  private takeFollowed(stored: ProfileFamily, lang: string) {
    const variant = this.family.variants[lang];
    const installed = stored.variants[lang];
    if (!variant || !installed) return;
    variant.option_aliases = clone(installed.option_aliases ?? {});
    variant.version_table = clone(installed.version_table);
  }

  /**
   * Undoes the match of the field `key` in the note after a new language or in the check
   * after a replace (TPL-22): the field takes back its place, format and options, disabled
   * as a lost field is, and its option aliases are those of before. The draft changes;
   * Save keeps it.
   */
  undoMatch(key: string): void {
    const summary = this.replaced;
    const pending = this.checked;
    const before = this.beforeTemplate[key];
    const has = (list: MatchedField[] | undefined) => list?.find((field) => field.key === key);
    const matched = has(summary?.matched) ?? has(pending?.matched);
    const lang = has(summary?.matched) ? summary?.lang : pending?.lang;
    if (!before || !matched || lang === undefined) return;
    this.rows[lang] = (this.rows[lang] ?? []).map((row) =>
      row.origKey === key ? { ...clone(before), uid: row.uid, state: "disabled" as const } : row,
    );
    const variant = this.family.variants[lang];
    if (variant) {
      const { [key]: _matched, ...others } = variant.option_aliases ?? {};
      const old = this.aliasesBefore[key];
      variant.option_aliases = old ? { ...others, [key]: old } : others;
    }
    if (summary && has(summary.matched)) {
      this.replaced = {
        ...summary,
        matched: summary.matched.filter((field) => field.key !== key),
        disabled: [...summary.disabled, matched.label],
      };
    } else if (pending) {
      this.checked = { ...pending, matched: pending.matched.filter((field) => field.key !== key) };
    }
  }

  /**
   * Splits the row `uid` of the shown variant into one field per place (`places` as
   * [`splitPlaces`] gives them), the new fields following it. Returns the uids of the rows
   * that took a place, the field's first; Save writes them to the marks.
   */
  split(uid: number, places: ProfilePlace[], name: string): number[] {
    const rows = this.rows[this.lang] ?? [];
    const at = rows.findIndex((row) => row.uid === uid);
    if (at < 0 || places.length < 2) return [];
    const split = splitRow(clone(rows[at]), places, rows.map((row) => row.key), name);
    this.rows[this.lang] = [...rows.slice(0, at), ...split, ...rows.slice(at + 1)];
    return split.map((row) => row.uid);
  }

  /**
   * Moves the row `uid` of the shown variant to the place of the suggested `field`
   * ("Associer à…", TPL-22), instead of adding a field. A check box group mapped by
   * position records its old options as aliases of the new ones.
   */
  associate(uid: number, field: ProfileField): OptionsMapping {
    const rows = this.rows[this.lang] ?? [];
    const row = rows.find((candidate) => candidate.uid === uid);
    if (!row) return null;
    const moved = associateRow(row, field);
    this.rows[this.lang] = rows.map((candidate) => (candidate.uid === uid ? moved.row : candidate));
    const variant = this.family.variants[this.lang];
    if (variant && moved.options === "mapped") {
      variant.option_aliases = aliasOptions(variant.option_aliases ?? {}, aliasKey(row), row.options, moved.row.options);
    }
    return moved.options;
  }

  /**
   * Moves the row `uid` of the shown variant one place up (`step` −1) or down (1). The
   * saved order is the order of the conversion form and of the Markdown starter. Returns
   * whether it moved.
   */
  moveRow(uid: number, step: -1 | 1): boolean {
    const rows = this.rows[this.lang] ?? [];
    const at = rows.findIndex((row) => row.uid === uid);
    const moved = at < 0 ? rows : moveTag(rows, at, at + step);
    if (moved === rows) return false;
    this.rows[this.lang] = moved;
    return true;
  }

  /**
   * Adds `alias` to the `option` of `row` in the shown variant (`option_aliases`, TPL-22):
   * a Markdown value that names it checks the box or picks the item of that option. Save
   * keeps it.
   */
  addAlias(row: FieldRow, alias: string, option: string): void {
    const variant = this.family.variants[this.lang];
    if (!variant || !alias.trim()) return;
    const key = aliasKey(row);
    const aliases = variant.option_aliases ?? {};
    variant.option_aliases = { ...aliases, [key]: { ...aliases[key], [alias.trim()]: option } };
  }

  /** Removes `alias` from the option aliases of `row` in the shown variant. */
  removeAlias(row: FieldRow, alias: string): void {
    const variant = this.family.variants[this.lang];
    const key = aliasKey(row);
    const own = variant?.option_aliases?.[key];
    if (!variant || !own) return;
    const { [alias]: _removed, ...kept } = own;
    const { [key]: _old, ...others } = variant.option_aliases ?? {};
    variant.option_aliases = Object.keys(kept).length > 0 ? { ...others, [key]: kept } : others;
  }
}
