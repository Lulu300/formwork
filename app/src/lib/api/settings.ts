// The app settings, the PDF engines and the profile folder.

import { invoke } from "@tauri-apps/api/core";

import type { DarkVariant, Theme } from "../appearance";
import type { Format } from "../convert";
import type { Language } from "../i18n";
import type { OnExisting, PdfEngine } from "./convert";
import type { Output } from "./results";

/** The view of the Convert tab at start (`settings::StartView`). */
export type StartView = "advanced" | "simple";

/** The side of the folder column on the home page (`settings::ColumnSide`). */
export type ColumnSide = "left" | "right";

/** What the app does once a conversion is done (`settings::AfterConversion`). */
export type AfterConversion = "show_result" | "open_file" | "open_folder" | "nothing";

/** The app settings (`settings::Settings`); `null` is the default of each that may be unset. */
export interface Settings {
  /** Profile preselected when the document names none; `null` for `default`. */
  default_profile: string | null;
  /** `null` for auto: the document and the profile decide. */
  pdf_engine: PdfEngine | null;
  /** Folder the outputs go to; `null` for next to the input. */
  output_folder: string | null;
  /** The folder chosen last, kept while the outputs go next to the input. */
  chosen_folder: string | null;
  /** `null` to follow the OS. */
  language: Language | null;
  theme: Theme;
  /** The dark theme of the automatic theme. */
  dark_variant: DarkVariant;
  /** Interface size in percent: one of `UI_SCALES`. */
  ui_scale: number;
  start_view: StartView;
  folder_column: ColumnSide;
  /** How many recent files the home page lists. */
  recent_count: number;
  /** The formats checked at first on the work screen: `docx` stands for the document, and `pdf`. */
  default_formats: Format[];
  on_existing: OnExisting;
  after_conversion: AfterConversion;
  /** The organization whose profiles the lists show: `null` for all, `""` for the profiles without one. */
  organization: string | null;
  /** Whether the app looks for a newer version a few seconds after it starts. */
  check_updates: boolean;
  /** Whether the font folders are checked against the ONLYOFFICE font list (PDF-16). */
  watch_fonts: boolean;
  /** The font folders watched besides the default ones of the OS. */
  font_folders: string[];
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
  /** The folders the settings name that do not exist on this computer; they stay in the settings. */
  missing_folders: string[];
}

/** A PDF engine found on this computer (`commands::app_settings::FoundEngine`). */
interface FoundEngine {
  engine: PdfEngine;
  /** e.g. `16.89`, when the engine's files tell it. */
  version: string | null;
  /** What is wrong with the engine, in the UI language: ONLYOFFICE with a stale font list (PDF-16). */
  warning: string | null;
}

/** The PDF engines found on this computer (`commands::app_settings::PdfEngines`). */
export interface PdfEngines {
  /** In the order `auto` tries them. */
  found: FoundEngine[];
  /** With no engine found, how to install LibreOffice, in the UI language. */
  install_help: string | null;
}

/** The profile folder, as Settings shows it (`commands::profiles_folder::ProfilesFolder`). */
export interface ProfilesFolder {
  /** The folder in use, or the one `config.json` names when it cannot be reached. */
  dir: string;
  /** `FORMWORK_HOME` is set: the folder is shown, not changed. */
  fixed: boolean;
  /** Why the folder cannot be used, in the UI language. */
  problem: string | null;
}

/** What happens to the current profiles when the profile folder changes (`formwork_ops::FolderMode`). */
export type FolderMode = "use_as_is" | "copy" | "move";

/** For a profile id in both folders: mine replaces the other one, or the new folder keeps its own. */
export type FolderChoice = "replace" | "keep";

/** The outcome of a profile folder change (`formwork_ops::FolderChange`). */
export type FolderChange =
  | { status: "changed"; dir: string; copied: string[] }
  /** Both folders hold these ids: nothing changed until each has a choice. */
  | { status: "conflicts"; ids: string[] };

/** The app settings from `settings.json` in the Formwork folder. */
export const settings = () => invoke<LoadedSettings>("settings");

/** Saves the app settings, replacing the file. */
export const saveSettings = (settings: Settings) => invoke<void>("save_settings", { settings });

/** The font folders of this OS that the font watch always includes. */
export const defaultFontFolders = () => invoke<string[]>("default_font_folders");

/** The PDF engines found on this computer with their versions, looked up again on each call. */
export const detectPdfEngines = () => invoke<PdfEngines>("detect_pdf_engines");

/**
 * Writes the settings in effect to a file chosen in the save dialog. An existing file is
 * replaced: the native save dialog already asked.
 */
export const exportSettings = (out: string) => invoke<void>("export_settings", { out, force: true });

/** Replaces the settings with those of an exported file. */
export const importSettings = (from: string) => invoke<LoadedSettings>("import_settings", { from });

/** Puts every setting back to its default; profiles, profile folder and history stay. */
export const resetSettings = () => invoke<LoadedSettings>("reset_settings");

/** The profile folder in use. */
export const profilesFolder = () => invoke<ProfilesFolder>("profiles_folder");

/** The ids of the profiles installed in `dir`, or in the profile folder in use. */
export const installedProfiles = (dir?: string) => invoke<string[]>("installed_profiles", { dir });

/**
 * Changes the profile folder (`null`: the default one), with the current profiles used as
 * they are, copied or moved. Ids in both folders need a choice each, else nothing changes.
 */
export const changeProfilesDir = (
  dir: string | null,
  mode: FolderMode,
  choices: Record<string, FolderChoice> = {},
) => invoke<Output<FolderChange>>("change_profiles_dir", { dir, mode, choices });

/** Shows the profile folder in the OS file manager. */
export const openProfilesDir = () => invoke<void>("open_profiles_dir");

/**
 * Writes every installed profile to a `.formwork-profiles` bundle chosen in the save
 * dialog. An existing file is replaced: the native save dialog already asked.
 */
export const exportAllProfiles = (out: string) =>
  invoke<Output<string[]>>("export_all_profiles", { out, force: true });

/** Deletes every installed profile; the built-in `default` stays. Returns the ids deleted. */
export const removeAllProfiles = () => invoke<string[]>("remove_all_profiles");
