// The draft of a profile in the editor: its state, what differs from the saved profile, and
// the edits of its rows, variant options and pending bakes.

import type { BakeRequest } from "$lib/api/layout";
import type { ProfileFamily, ProfileField, Variant } from "$lib/api/profile";
import type { Warning } from "$lib/api/results";
import type { ProfilePlace } from "$lib/api/templates";
import { changes } from "$lib/profiles/changes";
import {
  aliasKey,
  aliasOptions,
  associateRow,
  type FieldRow,
  type OptionsMapping,
  rekeyedAliases,
  renamedAliases,
  splitRow,
  toField,
  toRows,
} from "$lib/profiles/rows";
import { keptLinks, sameProperty } from "$lib/profiles/targets";
import { findProfile, profileList } from "$lib/profiles.svelte";
import { t } from "$lib/i18n/current.svelte";
import { moveTag } from "$lib/ui/tags";
import { showToast } from "$lib/ui/toasts.svelte";
import { familyParts, type Parts } from "$lib/parts";
import { advancedChanges } from "./advanced";
import { type Rules, windowDraft } from "./bake";
import { type EditorChange, layoutChanges } from "./layout";
import { clearedTexts, pruned, themeChanges } from "./theme";

/** The template file of a profile not installed yet. */
export interface NewTemplate {
  file: string;
  /** What inspecting it found, e.g. TPL-15. */
  warnings: Warning[];
}

/** What a new profile starts from: a Word template (or the blank one), or a built-in theme. */
export type Start = "word" | "theme";

/** A deep copy: `$state.snapshot` already copies plain data, so no second clone. */
export const clone = <T>(value: T): T => $state.snapshot(value) as T;

/** The fields of `rows`, by trimmed key; with the same key the last row wins. */
const fieldsOf = (rows: FieldRow[]) => Object.fromEntries(rows.map((row) => [row.key.trim(), toField(row)]));

/** A profile family with no variant yet: the start of a new profile. */
function emptyFamily(): ProfileFamily {
  return { id: "", name: "", default_lang: "", variants: {} };
}
/** The draft of an installed profile (`id`) or of a new one (`null`). */
export class ProfileDraft {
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

  /** Warnings of the last action, in the UI language. */
  warnings = $state<Warning[]>([]);

  /** The bakes confirmed in the Layout tab, by language, made at Save (L5). */
  bakes = $state<Record<string, BakeRequest>>({});

  /** What a new profile starts from. */
  start = $state<Start>("word");

  /** The language whose theme words window is open, from a card or Apparence; `null` when closed. */
  wordsFor = $state<string | null>(null);

  /** The language whose "Template texts" window is open, from a card or the check; `null` when closed. */
  textsFor = $state<string | null>(null);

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

  /** Takes `family` as the saved and edited profile, its rows included. */
  protected load(family: ProfileFamily) {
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
  protected sync(stored: ProfileFamily, rows: Record<string, FieldRow[]> = {}) {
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
