// Typed calls to the app commands (src-tauri/src/commands.rs), which wrap `formwork-ops`.

import { invoke } from "@tauri-apps/api/core";

import type { Format } from "./convert";
import type { Language } from "./i18n";

/** An installed profile; only the parts the window shows. */
export interface Profile {
  id: string;
  name: string;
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

/** Opens a file with its default app. */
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
