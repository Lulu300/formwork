// What the editor does to an installed profile at once: its languages and templates, the
// check of a replaced template and the theme part.

import type { OptionAliases, ProfileFamily, ProfileField } from "$lib/api/profile";
import type { AddedVariant } from "$lib/api/profiles";
import type { Output } from "$lib/api/results";
import type {
  CheckFix,
  EditedTexts,
  MarkReport,
  Replaced,
  ReplacedField,
  TemplateReport,
  TextEdit,
} from "$lib/api/templates";
import type { ThemeSlot } from "$lib/api/themes";
import * as profilesApi from "$lib/api/profiles";
import * as templatesApi from "$lib/api/templates";
import * as themesApi from "$lib/api/themes";
import { copyRow, type FieldRow, toRows } from "$lib/profiles/rows";
import { findProfile, reloadProfiles, renderInBackground } from "$lib/profiles.svelte";
import { fieldLabel, t } from "$lib/i18n/current.svelte";
import { showToast } from "$lib/ui/toasts.svelte";
import { type MatchedField, type PendingCheck, type ReplaceSummary, pendingCheck, replaceSummary } from "./replace";
import { withoutTexts } from "./theme";
import { clone } from "./editor-draft.svelte";
import { NewProfileDraft } from "./editor-new.svelte";

/** The editor's actions on languages, templates and the theme part. */
export class TemplateEditor extends NewProfileDraft {
  /**
   * What the last language added with its own template matched at the same position
   * (TPL-22) and disabled (TPL-20), until the user closes its note.
   */
  replaced = $state<ReplaceSummary | null>(null);

  /** The check of the last replaced template, until the user keeps it or goes back (TPL-23). */
  checked = $state<PendingCheck | null>(null);

  /** What a fix of the check asks the sections to show; the section clears it once shown. */
  focus = $state<CheckFix | null>(null);

  /** The rows of the variant before its last new template, by key: what undoing a match brings back. */
  private beforeTemplate: Record<string, FieldRow> = {};

  /** The option aliases of the variant before its last new template. */
  private aliasesBefore: OptionAliases = {};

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
}
