// Commands on a template: its places, links, texts, checks and marks.

import { invoke } from "@tauri-apps/api/core";

import type { BakeOutcome, BakeRequest, LayoutReport } from "./layout";
import type { Profile, ProfileFamily, ProfileField } from "./profile";
import type { Output, Warning } from "./results";

/** What kind of place of a template a field can target. */
export type PlaceKind = "control" | "property" | "choice" | "placeholder" | "text";

/** A place of a template that a field can target (`formwork_ops::ProfilePlace`, D10). */
export interface ProfilePlace {
  /** The target a field gives to write there, e.g. `text:Prénom NOM#2`. */
  target: string;
  kind: PlaceKind;
  part: "cover" | "header" | "footer";
  /** What the template shows there. */
  text: string;
  /** 1-based position among the identical texts; 1 for the other kinds. */
  occurrence: number;
  /** The label next to it; empty when there is none. */
  label: string;
  /** Inspection proposes a field for it. */
  proposed: boolean;
  /** A content control that is a Word drop-down list, which holds one value (TPL-41). */
  drop_down?: boolean;
  /** Keys of the edited fields that write there. */
  used_by: string[];
}

/** A field of a template replacement report. */
export interface ReplacedField {
  key: string;
  /** Its target in the new template; for a lost field, the target it keeps. */
  target: string;
  /** Its target in the old template, when a `text:…#n` occurrence moved or the field was matched by position. */
  moved_from?: string;
}

/** What replacing a template found (`formwork_ops::TemplateReport`, D10). */
export interface TemplateReport {
  found: ReplacedField[];
  /** Found at the same position in a template that is the same document translated (TPL-22). */
  matched: ReplacedField[];
  /** They become disabled and keep their target. */
  lost: ReplacedField[];
  /** The fields the new template suggests, by key. */
  new: Record<string, ProfileField>;
  /**
   * For the first Word template of a language that had the theme only: the fields it has
   * no place for, which become disabled and keep their settings.
   */
  disabled?: string[];
  /** The keys of the fields Formwork marked in the new copy of the template (TPL-28); absent when nothing was marked. */
  marked?: string[];
}

/** The fix the app offers for a problem of a template check (`formwork_ops::CheckFix`). */
export type CheckFix = { kind: "field"; key: string } | { kind: "body_start" } | { kind: "repair_properties" };

/** A problem a template check found: a warning with its pitfall ID, and its fix when the app has one. */
export interface CheckProblem extends Warning {
  fix?: CheckFix;
}

/** What checking a variant's Word template found (`formwork_ops::TemplateCheck`, TPL-23). */
export interface TemplateCheck {
  problems: CheckProblem[];
  /** The fields a pending replace matched at the same position (TPL-22). */
  matched: ReplacedField[];
  /** The sample document a preview draws converts: a preview can be rendered. */
  preview: boolean;
  /** The previous template is kept until the new one is accepted or restored. */
  pending: boolean;
}

/** What replacing a template did: the report on the fields and the check of the new template. */
export interface Replaced extends TemplateReport {
  check: TemplateCheck;
}

/** Detects the fields of a template; the proposed profile has an empty id, name and template. */
export const inspectTemplate = (file: string) =>
  invoke<Output<Profile>>("inspect_template", { file });

/** The language a variant made from a template file gets, e.g. `fr`; `und` when it states none. */
export const templateLanguage = (file: string) => invoke<string>("template_language", { file });

/** The places of a template file, each with the keys of `fields` that write there. */
export const templatePlaces = (file: string, fields: Record<string, ProfileField>) =>
  invoke<ProfilePlace[]>("template_places", { file, fields });

/** The places of an installed variant's template, each with the keys of `fields` that write there. */
export const profilePlaces = (id: string, lang: string, fields: Record<string, ProfileField>) =>
  invoke<ProfilePlace[]>("profile_places", { id, lang, fields });

/** What a style of a template formats (`formwork_ops::StyleKind`). */
export type StyleKind = "paragraph" | "character" | "table";

/** A style of a variant's Word template (`formwork_ops::TemplateStyle`). */
export interface TemplateStyle {
  id: string;
  /** The name Word shows, the one the profile's `styles` mapping holds. */
  name: string;
  kind: StyleKind;
  /** A style Word ships, not one the template's author made. */
  built_in: boolean;
}

/** The styles of an installed variant's Word template, in template order (TPL-15). */
export const templateStyles = (id: string, lang: string) =>
  invoke<TemplateStyle[]>("template_styles", { id, lang });

/** The fields and links being edited, and the properties to ask about (`formwork_ops::LinkQuery`). */
export interface LinkQuery {
  fields: Record<string, ProfileField>;
  linked: string[];
  names: string[];
}

/** Why a document property cannot be linked (TPL-40, `formwork_docx::LinkBlock`). */
export type LinkBlock =
  | { reason: "custom" | "no_field" }
  | { reason: "no_control"; key: string }
  | { reason: "control"; control: string };

/** Whether a document property can be linked to the places that show it (`formwork_docx::PropertyLink`). */
export interface PropertyLink {
  property: string;
  /** The variant links it, under this name or another of its names. */
  linked: boolean;
  /** Why it cannot be linked; `null` when it can. */
  blocked: LinkBlock | null;
}

/** Whether each property of `query` can be linked in a template file, for a profile not installed yet. */
export const templateLinks = (file: string, query: LinkQuery) =>
  invoke<PropertyLink[]>("template_links", { file, query });

/** Whether each property of `query` can be linked in the template of an installed variant. */
export const profileLinks = (id: string, lang: string, query: LinkQuery) =>
  invoke<PropertyLink[]>("profile_links", { id, lang, query });

/** What the template of an installed variant already does for each layout rule. */
export const templateLayout = (id: string, lang: string) =>
  invoke<LayoutReport>("template_layout", { id, lang });

/** The fields each variant's template suggests that no field uses yet: by language, then by key. */
export const profileSuggestions = (id: string) =>
  invoke<Record<string, Record<string, ProfileField>>>("profile_suggestions", { id });

/**
 * Gives a variant another template, reports the fields found, lost and new, and checks
 * the new template; the previous one is kept until accepted or restored. `dryRun` only
 * reports and checks.
 */
export const replaceTemplate = (id: string, lang: string, file: string, dryRun = false) =>
  invoke<Output<Replaced>>("replace_template", { id, lang, file, dryRun });

/**
 * Gives the variant `lang` the Word template of the language `from` (TPL-36), reported
 * and checked as a replace; the previous one is kept until accepted or restored. `dryRun`
 * only reports.
 */
export const copyTemplate = (id: string, lang: string, from: string, dryRun: boolean) =>
  invoke<Output<Replaced>>("copy_template", { id, lang, from, dryRun });

/** What a fixed text of a Word template belongs to (`formwork_core::template_text::TextPart`). */
export type TextPart = "cover" | "toc" | "version_table" | "header" | "footer";

/**
 * One fixed text of a variant's Word template (`formwork_core::template_text::TemplateText`):
 * a paragraph, each item that is not plain text a `{…}` token, a brace doubled.
 */
export interface TemplateText {
  /** Its part and rank, e.g. `document:12`, `footer1:0`; it stays across edits. */
  id: string;
  part: TextPart;
  text: string;
  /** The same paragraph in the variant's original; `null` when the original has none. */
  original: string | null;
  /** The paragraph style as the template stores its name. */
  style: string;
  /** What editing it also renames in the profile (TPL-35): `version_table.header` or `choice:<field key>`; absent when nothing. */
  renames?: string;
}

/** A new text for one fixed text, by id (`formwork_core::template_text::TextEdit`). */
export interface TextEdit {
  id: string;
  text: string;
}

/** What editing fixed texts did (`formwork_ops::EditedTexts`). */
export interface EditedTexts {
  /** The ids of the texts written. */
  changed: string[];
  /** Every fixed text, after the edit. */
  texts: TemplateText[];
  /** The saved family: a version table header or a checkbox label changes it (TPL-35). */
  profile: ProfileFamily;
}

/** The fixed texts of a variant's Word template: cover, TOC title, version table header, headers, footers. */
export const templateTexts = (id: string, lang: string) => invoke<TemplateText[]>("template_texts", { id, lang });

/** Writes new fixed texts into a variant's Word template and saves the profile at once (TPL-31 to TPL-35). */
export const editTemplateTexts = (id: string, lang: string, edits: TextEdit[]) =>
  invoke<Output<EditedTexts>>("edit_template_texts", { id, lang, edits });

/** Checks the Word template of a variant (TPL-23). */
export const checkTemplate = (id: string, lang: string) => invoke<TemplateCheck>("check_template", { id, lang });

/** Repairs the broken SharePoint properties part in a variant's stored template (TPL-39); whether it changed. */
export const repairTemplate = (id: string, lang: string) => invoke<boolean>("repair_template", { id, lang });

/** The languages of a profile whose new template is not accepted yet. */
export const pendingTemplates = (id: string) => invoke<string[]>("pending_templates", { id });

/** Keeps the new template of a variant: its previous one is deleted. */
export const acceptTemplate = (id: string, lang: string) => invoke<void>("accept_template", { id, lang });

/** Goes back to the template, fields and settings a variant had before its last replace. */
export const restoreTemplate = (id: string, lang: string) =>
  invoke<Output<ProfileFamily>>("restore_template", { id, lang });

/**
 * Bakes the layout rules of a variant into its template (L5): with `dryRun`, only
 * reports; with `out`, a file chosen in the save dialog, writes the fixed template there
 * and installs nothing; otherwise installs it, and the baked rules leave the variant.
 */
export const bakeTemplate = (
  id: string,
  lang: string,
  request: BakeRequest,
  target: { dryRun: true } | { out: string } | { install: true },
) =>
  invoke<Output<BakeOutcome>>("bake_template", {
    id,
    lang,
    layout: request.layout,
    pageNumbers: request.pageNumbers,
    align: request.align,
    dryRun: "dryRun" in target,
    out: "out" in target ? target.out : null,
  });

/**
 * Writes a variant's template to a file chosen in the save dialog, which already asked:
 * the file as the user gave it (`original`), else the marked copy the profile works with.
 */
export const exportTemplate = (id: string, lang: string, out: string, original = false) =>
  invoke<Output<null>>("export_template", { id, lang, original, out });

/** What happened to a variant's previews when its template was marked. */
export type PreviewsAfterMark = "none" | "kept" | "stale";

/** What marking the fields of a variant did (`formwork_ops::MarkReport`). */
export interface MarkReport {
  lang: string;
  /** The keys of the fields now marked in the template, in mapping order. */
  marked: string[];
  /** The template changed; false when it was marked already. */
  changed: boolean;
  /** The template as it was became the variant's original. */
  original_stored: boolean;
  previews: PreviewsAfterMark;
}

/** Marks the fields of a variant in its template (`dryRun`: only tells what would be). */
export const markTemplate = (id: string, lang: string, dryRun: boolean) =>
  invoke<Output<MarkReport>>("mark_template", { id, lang, dryRun });

/** Writes a copy of a variant's template to the Formwork cache, to open in Word; returns its path. */
export const templateCopy = (id: string, lang: string) =>
  invoke<string>("template_copy", { id, lang });
