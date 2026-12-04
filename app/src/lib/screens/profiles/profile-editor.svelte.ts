// The state of the profile editor (05-01 to 05-08): the profile being edited, its field
// rows per language, and the actions that change it.
//
// Name, organization, kind, output name, default language, fields, typography and layout
// are a draft until "Save". Adding or removing a language and replacing a template change
// the installed profile at once, since a new template needs its preview made (D11); the
// draft then takes the new state of the variants and keeps its other edits.

import * as api from "$lib/api";
import { installOrAsk } from "$lib/dialogs";
import type { MessageKey } from "$lib/i18n";
import {
  aliasOptions,
  associateRow,
  changes,
  copyRow,
  type FieldRow,
  fileStem,
  type OptionsMapping,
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
import { type EditorChange, layoutChanges } from "./layout";
import { type ReplaceSummary, replaceSummary } from "./replace";

/** The template file of a profile not installed yet. */
export interface NewTemplate {
  file: string;
  /** What inspecting it found, e.g. TPL-15. */
  warnings: api.Warning[];
}

/** Why saving did not happen: a command error, or rows that cannot become fields. */
export type SaveFailure = { message: string } | { key: MessageKey; params: Record<string, string> };

const clone = <T>(value: T): T => structuredClone($state.snapshot(value) as T);

/** A profile family with no variant yet: the start of a new profile. */
function emptyFamily(): api.ProfileFamily {
  return { id: "", name: "", default_lang: "", variants: {} };
}

/** The profile editor of an installed profile (`id`) or of a new one (`null`). */
export class ProfileEditor {
  /** The id of the installed profile; `null` until a new profile is saved. */
  readonly id: string | null;
  /** The profile is not listed (any more): there is nothing to edit. */
  readonly missing: boolean = false;
  /** The profile as installed, or as it started for a new one: what changes compare with. */
  saved = $state.raw<api.ProfileFamily>(emptyFamily());
  /** The edited profile; the fields of each variant are in `rows`. */
  family = $state<api.ProfileFamily>(emptyFamily());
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
  /** Warnings of the last action, in the UI language. */
  warnings = $state<api.Warning[]>([]);
  /**
   * What the last new template (a replace, or a language added with its own) matched at
   * the same position (TPL-22) and disabled (TPL-20), until the user closes its note.
   */
  replaced = $state<ReplaceSummary | null>(null);
  /** The rows of the variant before its last new template, by key: what undoing a match brings back. */
  private beforeTemplate: Record<string, FieldRow> = {};
  /** The option aliases of the variant before its last new template. */
  private aliasesBefore: api.OptionAliases = {};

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
  get variant(): api.Variant | undefined {
    return this.family.variants[this.lang];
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
  get edited(): api.ProfileFamily {
    const family = clone(this.family);
    for (const key of ["organization", "kind", "output_name"] as const) {
      const value = family[key]?.trim();
      if (value) family[key] = value;
      else delete family[key];
    }
    for (const [lang, rows] of Object.entries(this.rows)) {
      const variant = family.variants[lang];
      if (variant) variant.fields = Object.fromEntries(rows.map((row) => [row.key.trim(), toField(row)]));
    }
    return family;
  }

  /** What differs from the saved profile; a new profile lists nothing. */
  get changes(): EditorChange[] {
    if (this.isNew) return [];
    const edited = this.edited;
    return [...changes(this.saved, edited), ...layoutChanges(this.saved, edited)];
  }

  /** Leaving would lose something. */
  get dirty(): boolean {
    if (this.isNew) return this.template !== null || this.blank || this.family.name.trim() !== "";
    return this.changes.length > 0;
  }

  /** A new profile can be saved once it has a template (D14). */
  get canSave(): boolean {
    return !this.missing && (!this.isNew || this.template !== null || this.blank);
  }

  /** Takes `family` as the saved and edited profile, its rows included. */
  private load(family: api.ProfileFamily) {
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
  private sync(stored: api.ProfileFamily, rows: Record<string, FieldRow[]> = {}) {
    const saved = clone(this.saved);
    saved.variants = clone(stored.variants);
    saved.default_lang = stored.default_lang;
    saved.modified = stored.modified;
    this.saved = saved;
    const variants: Record<string, api.Variant> = {};
    const allRows: Record<string, FieldRow[]> = {};
    for (const [lang, variant] of Object.entries(stored.variants)) {
      const edited = this.family.variants[lang];
      variants[lang] = edited ? { ...edited, template: variant.template } : clone(variant);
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
    const [inspected, lang] = await Promise.all([api.inspectTemplate(file), api.templateLanguage(file)]);
    const { id: _id, name: _name, output_name, options, ...variant } = inspected.value;
    this.template = { file, warnings: inspected.warnings };
    this.warnings = inspected.warnings;
    this.blank = false;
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
    this.family.variants = clone(blank.variants);
    this.family.default_lang = blank.default_lang;
    this.rows = Object.fromEntries(
      Object.entries(blank.variants).map(([lang, variant]) => [lang, toRows(variant.fields)]),
    );
    this.lang = blank.default_lang;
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
    const id = await api.slug(name);
    if (!this.idTyped && this.family.name === name) this.family.id = id;
  }

  // Saving

  /**
   * Saves the profile. A new profile asks before replacing an installed one with the same
   * id. Returns the saved profile, `null` when the user declined, or what went wrong.
   */
  async save(): Promise<{ saved: api.ProfileFamily } | null | SaveFailure> {
    const edited = this.edited;
    for (const rows of Object.values(this.rows)) {
      const fields = toFields(rows);
      if ("key" in fields) return fields;
    }
    try {
      const saved = this.isNew ? await this.install(edited) : await api.saveProfile(edited);
      if (!saved) return null;
      this.warnings = saved.warnings;
      profileSaved(saved.value.id);
      await reloadProfiles();
      if (this.isNew) await renderMissingPreviews(saved.value.id);
      this.load(saved.value);
      return { saved: saved.value };
    } catch (e) {
      return { message: api.commandError(e).message };
    }
  }

  /** Installs a new profile: from its template file, or from the blank template then edited. */
  private async install(edited: api.ProfileFamily): Promise<api.Output<api.ProfileFamily> | undefined> {
    const id = edited.id.trim();
    if (this.template) {
      const lang = this.lang;
      const { variants, default_lang: _lang, modified: _modified, organization, kind, ...data } = edited;
      const profile: api.Profile = { ...data, id, ...variants[lang] };
      const info: api.FamilyInfo = { organization, kind, lang };
      const file = this.template.file;
      return installOrAsk((force) => api.saveNewProfile(profile, file, info, force));
    }
    const family = { ...edited, id };
    const saved = await installOrAsk((force) => api.saveBlankProfile(family, force));
    return saved && { value: saved, warnings: [] };
  }

  // Languages and templates of an installed profile

  /**
   * Adds a language: a copy of the shown variant as edited, with `template` when given.
   * With a template, its fields are the installed ones, which follow the template (TPL-22,
   * TPL-20), and `replaced` names them by their `labels`. Its preview is made in the
   * background.
   */
  async addLanguage(lang: string, template?: string, labels: Record<string, string> = {}): Promise<void> {
    if (this.id === null) return;
    const from = this.lang;
    const before = this.saved.variants[from]?.fields ?? {};
    const added = await api.addVariant(this.id, lang, from, template);
    this.warnings = added.warnings;
    const { family: stored, report } = added.value;
    const fields = stored.variants[lang]?.fields ?? {};
    const rows = report ? toRows(fields) : clone(this.rows[from] ?? []).map(copyRow);
    // Undoing a match gives back the copied field, with none of the aliases the match gave.
    if (report) this.remember(toRows(before), {});
    this.sync(stored, { [lang]: rows });
    const variant = this.family.variants[lang];
    const source = this.family.variants[from];
    if (variant && source) this.family.variants[lang] = { ...clone(source), template: variant.template };
    this.takeFollowed(stored, lang);
    if (report) this.replaced = replaceSummary(lang, { value: report, warnings: added.warnings }, labels, "added");
    this.lang = lang;
    await reloadProfiles();
    renderInBackground(this.id, lang);
  }

  /** Removes a language from the installed profile. */
  async removeLanguage(lang: string): Promise<void> {
    if (this.id === null) return;
    const removed = await api.removeVariant(this.id, lang);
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
   * place, format and options (TPL-22), the lost ones become disabled (D10), and
   * `replaced` names them by their `labels`; the preview is made again in the background.
   */
  async replaceTemplate(
    lang: string,
    file: string,
    labels: Record<string, string>,
  ): Promise<api.TemplateReport | undefined> {
    if (this.id === null) {
      await this.chooseTemplate(file);
      return undefined;
    }
    const before = this.rows[lang] ?? [];
    this.remember(before, this.family.variants[lang]?.option_aliases);
    const replaced = await api.replaceTemplate(this.id, lang, file);
    this.warnings = replaced.warnings;
    this.replaced = replaceSummary(lang, replaced, labels);
    const report = replaced.value;
    await reloadProfiles();
    const stored = findProfile(this.id);
    if (stored) {
      const fields = stored.variants[lang]?.fields ?? {};
      const has = (list: api.ReplacedField[], key: string | null) => list.find((field) => field.key === key);
      const rows = before.map((row) => {
        const found = has(report.found, row.origKey);
        const field = row.origKey === null ? undefined : fields[row.origKey];
        if (found) return { ...row, target: found.target };
        if (field && has(report.matched, row.origKey)) return this.matchedRow(row, field);
        return has(report.lost, row.origKey) ? { ...row, state: "disabled" as const } : row;
      });
      this.sync(stored, { [lang]: rows });
      this.takeFollowed(stored, lang);
    }
    renderInBackground(this.id, lang);
    return report;
  }

  /** `row` as the installed `field` it was matched to: its place, format, options and default, with its key, label and state. */
  private matchedRow(row: FieldRow, field: api.ProfileField): FieldRow {
    const [installed] = toRows({ [row.origKey ?? row.key]: field });
    return installed ? { ...installed, uid: row.uid, key: row.key, label: row.label, state: row.state } : row;
  }

  /** Keeps the rows and option aliases of a variant before a new template, for undoing a match. */
  private remember(rows: FieldRow[], aliases: api.OptionAliases | undefined) {
    this.beforeTemplate = Object.fromEntries(
      rows.filter((row) => row.origKey !== null).map((row) => [row.origKey, clone(row)]),
    );
    this.aliasesBefore = clone(aliases ?? {});
  }

  /** The draft variant `lang` takes what a new template changed in the installed one: its option aliases and version table. */
  private takeFollowed(stored: api.ProfileFamily, lang: string) {
    const variant = this.family.variants[lang];
    const installed = stored.variants[lang];
    if (!variant || !installed) return;
    variant.option_aliases = clone(installed.option_aliases ?? {});
    variant.version_table = clone(installed.version_table);
  }

  /**
   * Undoes the match of the field `key` in the note after a new template (TPL-22): the
   * field takes back its place, format and options, disabled as a lost field is, and its
   * option aliases are those of before. The draft changes; Save keeps it.
   */
  undoMatch(key: string): void {
    const summary = this.replaced;
    const before = this.beforeTemplate[key];
    const matched = summary?.matched.find((field) => field.key === key);
    if (!summary || !before || !matched) return;
    const { lang } = summary;
    this.rows[lang] = (this.rows[lang] ?? []).map((row) =>
      row.origKey === key ? { ...clone(before), uid: row.uid, state: "disabled" as const } : row,
    );
    const variant = this.family.variants[lang];
    if (variant) {
      const { [key]: _matched, ...others } = variant.option_aliases ?? {};
      const old = this.aliasesBefore[key];
      variant.option_aliases = old ? { ...others, [key]: old } : others;
    }
    this.replaced = {
      ...summary,
      matched: summary.matched.filter((field) => field.key !== key),
      disabled: [...summary.disabled, matched.label],
    };
  }

  /**
   * Moves the row `uid` of the shown variant to the place of the suggested `field`
   * ("Associer à…", TPL-22), instead of adding a field. A check box group mapped by
   * position records its old options as aliases of the new ones.
   */
  associate(uid: number, field: api.ProfileField): OptionsMapping {
    const rows = this.rows[this.lang] ?? [];
    const row = rows.find((candidate) => candidate.uid === uid);
    if (!row) return null;
    const moved = associateRow(row, field);
    this.rows[this.lang] = rows.map((candidate) => (candidate.uid === uid ? moved.row : candidate));
    const variant = this.family.variants[this.lang];
    if (variant && moved.options === "mapped") {
      variant.option_aliases = aliasOptions(variant.option_aliases ?? {}, row.key, row.options, moved.row.options);
    }
    return moved.options;
  }
}
