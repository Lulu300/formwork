// Typed calls to the app commands (src-tauri/src/commands.rs), which wrap `formwork-ops`.

import { invoke } from "@tauri-apps/api/core";

import type { Format } from "./convert";
import type { Language } from "./i18n";

/** One field of a profile (`formwork_core::profile::Field`); unset parts are absent. */
export interface ProfileField {
  /** Place in the template, e.g. `text:TITRE`; absent only for a disabled field. */
  target?: string;
  /** Front matter key to read, when it differs from the field key. */
  source?: string;
  required?: boolean;
  format?: string;
  /** Allowed values of a `choice:` target. */
  options?: string[];
  default?: string;
  disabled?: boolean;
  /** Name shown in the conversion form; absent: the usual name of a reserved key, else the key. */
  label?: string;
}

/**
 * A profile (`formwork_core::profile::Profile`): the default language variant of a profile
 * family, merged with the family's id, name and output name. The window edits the parts
 * above `body`; the body start, version table, styles and options travel back unchanged.
 */
export interface Profile {
  id: string;
  name: string;
  /** File name of the template inside the package, `.docx` or `.dotx`. */
  template: string;
  output_name?: string;
  /** In `profile.yaml` order. */
  fields: Record<string, ProfileField>;
  body: unknown;
  version_table?: unknown;
  styles?: unknown;
  options?: unknown;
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

/** The installed profiles and the built-in `default`. */
export const listProfiles = () => invoke<Output<Profile[]>>("list_profiles");

/** Whether a profile file is installed; the built-in `default` alone is not. */
export const isInstalled = (id: string) => invoke<boolean>("is_installed", { id });

/** A readable profile id for a label, e.g. a profile name or a template file name. */
export const slug = (text: string) => invoke<string>("slug", { text });

/** Detects the fields of a template; the proposed profile has an empty id, name and template. */
export const inspectTemplate = (file: string) =>
  invoke<Output<Profile>>("inspect_template", { file });

/** Installs a copy of the built-in `default` under a new id; an empty name takes the id. */
export const newBlankProfile = (id: string, name: string, force = false) =>
  invoke<Profile>("new_blank_profile", { id, name, force });

/** Installs the profile edited after `inspectTemplate`, with the template it inspected. */
export const saveNewProfile = (profile: Profile, file: string, force = false) =>
  invoke<Output<Profile>>("save_new_profile", { profile, file, force });

/** Saves an edited installed profile with the template it already has. */
export const updateProfile = (profile: Profile) => invoke<Profile>("update_profile", { profile });

/** Gives an installed profile another template and keeps its mapping. */
export const replaceTemplate = (id: string, file: string) =>
  invoke<Output<Profile>>("replace_template", { id, file });

/** Writes a profile to a `.formwork-profile` file; an existing file is replaced only with `force`. */
export const exportProfile = (id: string, out: string, force = false) =>
  invoke<void>("export_profile", { id, out, force });

/** Writes the template of a profile to a file the window may then open; see `exportProfile` for `force`. */
export const exportTemplate = (id: string, out: string, force = false) =>
  invoke<void>("export_template", { id, out, force });

/** Deletes an installed profile; removing `default` brings the built-in one back. */
export const removeProfile = (id: string) => invoke<void>("remove_profile", { id });

/** Installs a `.formwork-profile` file; an installed profile with the same id is replaced only with `force`. */
export const importProfile = (file: string, force = false) =>
  invoke<Profile>("import_profile", { file, force });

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
