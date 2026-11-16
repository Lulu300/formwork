// Typed calls to the app commands (src-tauri/src/commands.rs), which wrap `formwork-ops`.

import { invoke } from "@tauri-apps/api/core";

import type { Format } from "./convert";
import type { Language } from "./i18n";

/**
 * The default value of a field (D8), used only when the document has no value: a fixed
 * text, or for a date field the day of the conversion or the day the input file was last
 * modified.
 */
export type FieldDefault = string | { date: "conversion" | "file" };

/** One field of a profile variant (`formwork_core::profile::Field`); unset parts are absent. */
export interface ProfileField {
  /** Place in the template, e.g. `text:TITRE`; absent only for a disabled field. */
  target?: string;
  /** Front matter key to read, when it differs from the field key. */
  source?: string;
  required?: boolean;
  /** Date format in LDML letters (`dd/MM/yyyy`) or version format (`x.yz`). */
  format?: string;
  /** Allowed values of a `choice:` target. */
  options?: string[];
  default?: FieldDefault;
  disabled?: boolean;
  /** Name shown in the conversion form; absent: the usual name of a reserved key, else the key. */
  label?: string;
}

/** Space before `; : ! ?` (SPEC §7.1). */
export type SpaceBefore = "thin" | "nbsp" | "none" | "keep";
/** What straight double quotes become. */
export type Quotes = "french" | "english" | "german" | "keep";
/** What a spaced em dash becomes. */
export type EmDash = "keep" | "semicolon" | "comma" | "colon" | "en_dash" | "parentheses";
/** How numbers in the text are written. */
export type Numbers = "keep" | "french" | "german" | "english" | "plain";

/**
 * The typography record of a variant (`formwork_core::typography::Typography`). A rule
 * left out follows the variant language.
 */
export interface Typography {
  /** `false` skips every rule; absent means on. */
  enabled?: boolean;
  space_before?: SpaceBefore;
  quotes?: Quotes;
  apostrophe?: boolean;
  ellipsis?: boolean;
  em_dash?: EmDash;
  /** `keep` or a date format in LDML letters. */
  dates?: string;
  numbers?: Numbers;
  hyphenation?: boolean;
}

/** The tool options of a variant; the window edits `clean_file_names` and keeps the others. */
export interface VariantOptions {
  /** Names built from the output name pattern lose accents, spaces and symbols (D16); on when absent. */
  clean_file_names?: boolean;
  [option: string]: unknown;
}

/**
 * One language variant of a profile (`formwork_core::family::Variant`). The window edits
 * the fields, the options and the typography; the template path, body start, version
 * table and styles travel back unchanged.
 */
export interface Variant {
  /** Path of the template inside the package, e.g. `templates/fr.docx`. */
  template: string;
  body: unknown;
  /** In `profile.yaml` order. */
  fields: Record<string, ProfileField>;
  version_table?: unknown;
  styles?: unknown;
  options: VariantOptions;
  typography?: Typography;
}

/** A profile: a family of language variants (`formwork_core::family::ProfileFamily`, D5). */
export interface ProfileFamily {
  id: string;
  name: string;
  organization?: string;
  /** Kind of document, e.g. `Report`. */
  kind?: string;
  output_name?: string;
  /** Key of the variant used when no language is asked for. */
  default_lang: string;
  /** Last save, UTC; absent in files saved before 3.0.0. */
  modified?: string;
  /** By language code, e.g. `fr`, in `profile.yaml` order. */
  variants: Record<string, Variant>;
}

/**
 * One variant merged with its family's id, name and output name pattern
 * (`formwork_core::profile::Profile`): what inspecting a template proposes for a new profile.
 */
export interface Profile extends Omit<Variant, "options"> {
  id: string;
  name: string;
  output_name?: string;
  options?: VariantOptions;
}

/** The family data of a new profile that its variant does not hold (`formwork_ops::FamilyInfo`). */
export interface FamilyInfo {
  organization?: string;
  kind?: string;
  /** Language of the variant; detected from the template when absent. */
  lang?: string;
}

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
  /** Keys of the edited fields that write there. */
  used_by: string[];
}

/** A field of a template replacement report. */
export interface ReplacedField {
  key: string;
  /** Its target in the new template; for a lost field, the target it keeps. */
  target: string;
  /** Its target in the old template, when a `text:…#n` occurrence moved. */
  moved_from?: string;
}

/** What replacing a template found (`formwork_ops::TemplateReport`, D10). */
export interface TemplateReport {
  found: ReplacedField[];
  /** They become disabled and keep their target. */
  lost: ReplacedField[];
  /** The fields the new template suggests, by key. */
  new: Record<string, ProfileField>;
}

/** The preview images of a variant as files under the Formwork folder (`formwork_ops::Preview`, D11). */
export interface Preview {
  lang: string;
  /** Page count of the sample document; the images show the first pages only. */
  pages: number;
  /** `word` or `libreoffice`. */
  engine: string;
  /** When the images were made, local time. */
  date: string;
  files: string[];
}

/** A profile of a bundle file (`formwork_ops::BundleEntry`, D13). */
export interface BundleEntry {
  id: string;
  name: string;
  organization?: string;
  kind?: string;
  languages: string[];
  modified?: string;
  status: "new" | "installed";
  /** When the installed profile with this id was last saved. */
  installed_modified?: string;
}

/** What to do with a bundle profile whose id is installed. */
export type ImportChoice = "replace" | "keep_both" | "skip";

/** What importing did with one profile of a bundle (`formwork_ops::ImportedProfile`). */
export interface ImportedProfile {
  id: string;
  /** The id it is installed under; absent when it was not imported. */
  installed_as?: string;
  outcome: "added" | "replaced" | "kept_both" | "skipped" | "conflict";
}

/** One field of the metadata form (`formwork_ops::FormField`). */
export interface FormField {
  key: string;
  required: boolean;
  value: string | null;
  format: string | null;
  default: string | null;
  options: string[];
}

/** The metadata form of a Markdown file (`formwork_ops::Form`). */
export interface Form {
  profile: string;
  fields: FormField[];
}

/** A non-fatal problem, identified by its pitfall ID. */
export interface Warning {
  id: string;
  /** The explanation, in the UI language. */
  message: string;
  location: { line: number } | { paragraph: { part: string; index: number } } | null;
}

/** A value and the warnings raised while producing it. */
export interface Output<T> {
  value: T;
  warnings: Warning[];
}

/** What a conversion wrote (`formwork_ops::Converted`). */
export interface Converted {
  output: string;
  images: string[];
  review: string | null;
  profile: string;
  /** Language of the profile variant used, e.g. `fr`. */
  lang: string;
  input_updated: boolean;
  /** The PDF, when one was written. */
  pdf?: string;
  /** The engine that wrote the PDF. */
  pdf_engine?: PdfEngine;
}

/** A PDF engine Formwork can drive (`formwork_pdf::Engine::id`). */
export type PdfEngine = "word" | "libreoffice";

/** What to convert (`formwork_ops::ConvertRequest`). Omitted parts take the ops defaults. */
export interface ConvertRequest {
  input: string;
  /** Names the document when one is asked for, else the PDF. */
  output?: string;
  /** Folder for the default outputs when `output` is not set; their names stay the default ones. */
  output_dir?: string;
  /** The formats to write; empty or omitted: the other document format. */
  to?: Format[];
  /** Omitted: the document's engine, else the profile's, else auto. */
  pdf_engine?: PdfEngine;
  profile?: string;
  /** Language of the profile variant; omitted: the document's, else the profile's default. */
  lang?: string;
  values?: Record<string, string>;
  allow_missing?: boolean;
  force?: boolean;
  write_back?: boolean;
}

/** The app settings (`settings::Settings`); `null` is the default of each. */
export interface Settings {
  /** Profile preselected when the document names none; `null` for `default`. */
  default_profile: string | null;
  /** `null` for auto: the document and the profile decide. */
  pdf_engine: PdfEngine | null;
  /** Folder the outputs go to; `null` for next to the input. */
  output_folder: string | null;
  /** `null` to follow the OS. */
  language: Language | null;
}

/** The settings and what loading them found (`settings::LoadedSettings`). */
export interface LoadedSettings {
  settings: Settings;
  /** The settings file. */
  file: string;
  /** The file could not be read: the defaults are in effect until the next change. */
  unreadable: boolean;
  /** The default profile the file names, which is not installed any more. */
  missing_profile: string | null;
}

/** What failed: the window asks before retrying an existing output or profile (`ErrorKind`). */
export type ErrorKind = "output_exists" | "profile_exists" | "other";

/** A failed command (`CommandError`). */
export interface CommandError {
  /** The engine message, in the UI language. */
  message: string;
  kind: ErrorKind;
  /** The existing output file (`output_exists`) or profile id (`profile_exists`). */
  subject: string | null;
}

/** The OS language tag, e.g. `fr-FR`; empty when unknown. */
export const locale = () => invoke<string>("locale");

/** Sets the language of the warnings and errors the commands return. */
export const setLanguage = (language: Language) => invoke<void>("set_language", { language });

/** The installed profiles and the built-in `default`, sorted by id, with PRF-01 for unreadable files. */
export const listProfiles = () => invoke<Output<ProfileFamily[]>>("list_profiles");

/** Whether a profile file is installed; the built-in `default` alone is not. */
export const isInstalled = (id: string) => invoke<boolean>("is_installed", { id });

/** A readable id or field key for a label (SPEC §10), e.g. `Rapport d'activité` → `rapport-activite`. */
export const slug = (text: string) => invoke<string>("slug", { text });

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

/** The fields each variant's template suggests that no field uses yet: by language, then by key. */
export const profileSuggestions = (id: string) =>
  invoke<Record<string, Record<string, ProfileField>>>("profile_suggestions", { id });

/**
 * Installs a new profile started from the blank template, as edited, in one write: nothing
 * is installed when it fails. An empty name takes the id.
 */
export const saveBlankProfile = (family: ProfileFamily, force = false) =>
  invoke<ProfileFamily>("save_blank_profile", { family, force });

/** Installs a new profile: the variant edited after `inspectTemplate`, with its template file. */
export const saveNewProfile = (profile: Profile, file: string, info: FamilyInfo, force = false) =>
  invoke<Output<ProfileFamily>>("save_new_profile", { profile, file, info, force });

/** Saves an edited installed family; its variants keep their templates. */
export const saveProfile = (family: ProfileFamily) =>
  invoke<Output<ProfileFamily>>("save_profile", { family });

/** Adds a language: a copy of the variant `copyFrom`, with the template `template` when given. */
export const addVariant = (id: string, lang: string, copyFrom: string, template?: string) =>
  invoke<Output<ProfileFamily>>("add_variant", { id, lang, copyFrom, template });

/** Removes a language; the last one cannot be removed (PRF-04 when the default goes). */
export const removeVariant = (id: string, lang: string) =>
  invoke<Output<ProfileFamily>>("remove_variant", { id, lang });

/** Gives a variant another template and reports the fields found, lost and new; `dryRun` only reports. */
export const replaceTemplate = (id: string, lang: string, file: string, dryRun = false) =>
  invoke<Output<TemplateReport>>("replace_template", { id, lang, file, dryRun });

/** Writes a profile to a `.formwork-profile` file; an existing file is replaced only with `force`. */
export const exportProfile = (id: string, out: string, force = false) =>
  invoke<Output<null>>("export_profile", { id, out, force });

/** Writes a copy of a variant's template to the Formwork cache, to open in Word; returns its path. */
export const templateCopy = (id: string, lang: string) =>
  invoke<string>("template_copy", { id, lang });

/** Deletes an installed profile; removing `default` brings the built-in one back. */
export const removeProfile = (id: string) => invoke<void>("remove_profile", { id });

/** Installs a `.formwork-profile` file; an installed profile with the same id is replaced only with `force`. */
export const importProfile = (file: string, force = false) =>
  invoke<Output<ProfileFamily>>("import_profile", { file, force });

/** The profiles of a `.formwork-profiles` bundle or a `.formwork-profile` file, new or installed. */
export const readBundle = (file: string) => invoke<BundleEntry[]>("read_bundle", { file });

/** Installs the profiles of a bundle; an installed id follows its choice, else is left out. */
export const importProfiles = (file: string, choices: Record<string, ImportChoice>) =>
  invoke<Output<ImportedProfile[]>>("import_profiles", { file, choices });

/** The preview images of a variant; `null` when it has none. */
export const profilePreviews = (id: string, lang: string) =>
  invoke<Output<Preview | null>>("profile_previews", { id, lang });

/** Renders the preview images of a variant through Word or LibreOffice; takes seconds. */
export const renderPreview = (id: string, lang: string, engine: PdfEngine | null) =>
  invoke<Output<Preview>>("render_preview", { id, lang, engine });

/** The output name, without extension, that the variant `lang` of `family` gives these values; `null` without one. */
export const outputNamePreview = (family: ProfileFamily, lang: string, values: Record<string, string>) =>
  invoke<string | null>("output_name_preview", { family, lang, values });

/** An ISO date written with a date format in the language `lang`. */
export const dateExample = (date: string, format: string, lang: string) =>
  invoke<Output<string>>("date_example", { date, format, lang });

/** `text` as the typography record of a variant in the language `lang` writes it. */
export const typesetSample = (typography: Typography, lang: string, text: string) =>
  invoke<Output<string>>("typeset_sample", { typography, lang, text });

/** The typography record with every rule at the default of the language `lang`. */
export const typographyDefaults = (lang: string) =>
  invoke<Required<Omit<Typography, "enabled">>>("typography_defaults", { lang });

/** The metadata form of a Markdown file, for `profile` or the document's profile. */
export const form = (input: string, profile?: string) =>
  invoke<Form>("form", { input, profile });

/** The profile the document names, installed or not; `null` when it names none. */
export const documentProfile = (input: string) =>
  invoke<string | null>("document_profile", { input });

/** The files `convert` would write for `request`: the document, then the PDF. */
export const outputPaths = (request: ConvertRequest) =>
  invoke<string[]>("output_paths", { request });

/** Converts a file and writes the result. */
export const convert = (request: ConvertRequest) =>
  invoke<Output<Converted>>("convert", { request });

/** Opens a file of the last conversion, or the last template written, with its default app. */
export const openPath = (path: string) => invoke<void>("open_path", { path });

/** Shows a file in the OS file manager. */
export const revealPath = (path: string) => invoke<void>("reveal_path", { path });

/** The PDF engines found on this computer, looked up again on each call. */
export const pdfEngines = () => invoke<PdfEngine[]>("pdf_engines");

/** The app settings from `settings.json` in the Formwork folder. */
export const settings = () => invoke<LoadedSettings>("settings");

/** Saves the app settings, replacing the file. */
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });

/** A rejected command as a `CommandError`; any other error is of kind `other`. */
export function commandError(error: unknown): CommandError {
  if (typeof error === "object" && error !== null && "kind" in error && "message" in error) {
    return error as CommandError;
  }
  const message =
    typeof error === "object" && error !== null && "message" in error
      ? String((error as { message: unknown }).message)
      : String(error);
  return { message, kind: "other", subject: null };
}
