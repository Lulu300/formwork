// Commands on installed profiles: list, save, import, export and preview.

import { invoke } from "@tauri-apps/api/core";

import type { Parts } from "../parts";
import type { PdfEngine } from "./convert";
import type { FamilyInfo, Profile, ProfileFamily, Typography } from "./profile";
import type { Output } from "./results";
import type { TemplateReport } from "./templates";

/** The preview images of a variant as files under the Formwork folder (`formwork_ops::Preview`, D11). */
export interface Preview {
  lang: string;
  /** Page count of the sample document; the images show the first pages only. */
  pages: number;
  /** `word`, `libreoffice`, `onlyoffice`, or `theme` for theme pages. */
  engine: string;
  /** When the images were made, local time. */
  date: string;
  files: string[];
  /** Compact thumbnail paths matching `files`, used by cards, gallery tiles and pager strips. */
  thumbs?: string[];
  /**
   * The images were rendered before a change counted in the profile hash (template,
   * styles, typography, layout…), so they may not show the profile any more. Only
   * `profilePreviews` tells; a render just made is never stale.
   */
  stale?: boolean;
}

/** A profile of a bundle file (`formwork_ops::BundleEntry`, D13). */
export interface BundleEntry {
  id: string;
  name: string;
  organization?: string;
  kind?: string;
  languages: string[];
  /** What it can produce. */
  parts: Parts;
  /** Its theme carries custom Typst or CSS, which can change what a document shows: import it only from someone you trust. */
  custom_theme?: boolean;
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

/** The installed profiles and the built-in `default`, sorted by id, with PRF-01 for unreadable files. */
export const listProfiles = () => invoke<Output<ProfileFamily[]>>("list_profiles");

/** Whether a profile file is installed; the built-in `default` alone is not. */
export const isInstalled = (id: string) => invoke<boolean>("is_installed", { id });

/** A readable id or field key for a label (SPEC §10), e.g. `Rapport d'activité` → `rapport-activite`. */
export const slug = (text: string) => invoke<string>("slug", { text });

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

/** What adding a language did (`formwork_ops::AddedVariant`). */
export interface AddedVariant {
  family: ProfileFamily;
  /** With a template of its own: what became of the fields copied (TPL-22, TPL-20). */
  report?: TemplateReport;
}

/** Adds a language: a copy of the variant `copyFrom`, with the template `template` when given. */
export const addVariant = (id: string, lang: string, copyFrom: string, template?: string) =>
  invoke<Output<AddedVariant>>("add_variant", { id, lang, copyFrom, template });

/** Removes a language; the last one cannot be removed (PRF-04 when the default goes). */
export const removeVariant = (id: string, lang: string) =>
  invoke<Output<ProfileFamily>>("remove_variant", { id, lang });

/**
 * Writes a profile to a `.formwork-profile` file chosen in the save dialog. An existing
 * file is replaced: the native save dialog already asked.
 */
export const exportProfile = (id: string, out: string) =>
  invoke<Output<null>>("export_profile", { id, out, force: true });

/** Deletes an installed profile; removing `default` brings the built-in one back. */
export const removeProfile = (id: string) => invoke<void>("remove_profile", { id });

/** The profiles of a `.formwork-profiles` bundle or a `.formwork-profile` file, new or installed. */
export const readBundle = (file: string) => invoke<Output<BundleEntry[]>>("read_bundle", { file });

/** Installs the profiles of a bundle; an installed id follows its choice, else is left out. */
export const importProfiles = (file: string, choices: Record<string, ImportChoice>) =>
  invoke<Output<ImportedProfile[]>>("import_profiles", { file, choices });

/** The preview images of a variant, and whether they are stale; `null` when it has none. */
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
