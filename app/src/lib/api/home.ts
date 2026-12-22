// The home page: the conversion history and the pinned folders (history.rs, pinned.rs).

import { invoke } from "@tauri-apps/api/core";

import type { Format } from "../convert";
import type { PdfMaker } from "./convert";
import type { LanguageSource } from "./documents";

/** Where a converted file stands against its last conversion (`history::Status`). */
type FileStatus = "up_to_date" | "modified" | "missing";

/** The last conversion of a file (`history::Recent`). */
export interface Conversion {
  input: string;
  /** When, in milliseconds since the Unix epoch. */
  time: number;
  profile: string;
  /** Language of the profile variant used, e.g. `fr`. */
  lang: string;
  /** The formats asked for: the document format first, then PDF, then the web page. */
  formats: Format[];
  /** The document written, else the PDF, else the web page. */
  output: string;
  pdf: string | null;
  review: string | null;
  /** The web page, when one was written. */
  html?: string;
  /** What made the PDF, or was to make the PDF that failed. */
  pdf_engine?: PdfMaker | "auto";
  /** The built-in theme used instead of a profile; `profile` is then empty. */
  theme?: string;
  /** The field values the conversion was given, for a theme PDF made again. */
  values?: Record<string, string>;
  /** The conversion ran with required fields left empty. */
  allow_missing?: boolean;
  /** The catalog key of the error of a PDF asked for that failed (D18), until a PDF is made. */
  pdf_error?: string;
  status: FileStatus;
  /** The files written that still exist. */
  existing: string[];
}

/** How many conversions used a profile (`history::ProfileUse`). */
export interface ProfileUse {
  profile: string;
  count: number;
}

/** The profile of a pinned folder and the language of its variant (`pinned::FolderProfile`). */
export interface FolderProfile {
  /** The profile id, or with `theme` a built-in theme id. */
  id: string;
  /** `null`: the document's language, else the profile's default. */
  lang: string | null;
  /** `id` names a built-in theme, which converts instead of a profile. */
  theme?: boolean;
}

/** Where the files converted from a pinned folder go (`pinned::FolderOutput`). */
export type FolderOutput = { kind: "beside" } | { kind: "general" } | { kind: "folder"; path: string };

/** A folder pinned to the home page (`pinned::PinnedFolder`). */
export interface PinnedFolder {
  path: string;
  /** `null`: the default profile. */
  profile: FolderProfile | null;
  output: FolderOutput;
}

/** Whether a folder can be read (`pinned::Access`). */
type FolderAccess = "available" | "unreachable" | "denied";

/** A pinned folder as the folder column shows it (`pinned::FolderState`). */
export interface FolderState {
  path: string;
  access: FolderAccess;
  /** The `.md` and `.docx` files at its top level. */
  files: number;
  /** The files under it modified since their last conversion. */
  modified: number;
}

/** A subfolder or a Markdown or Word file of a pinned folder (`pinned::Item`). */
export interface FolderItem {
  name: string;
  path: string;
  folder: boolean;
  /** Last modified, in milliseconds since the Unix epoch. */
  modified: number | null;
  /** The last conversion in the history; `null` if never converted in the app. */
  conversion: Conversion | null;
  /** The file whose last conversion wrote this one, e.g. the Markdown of a DOCX. */
  source: string | null;
}

/** One level of a pinned folder (`pinned::Listing`). */
export interface Listing {
  access: FolderAccess;
  items: FolderItem[];
}

/** What a file says about itself (`formwork_ops::DocumentSummary`). */
export interface DocumentSummary {
  title: string | null;
  author: string[];
  date: string | null;
  version: string | null;
  profile: string | null;
  lang: { lang: string; source: LanguageSource } | null;
  /** Every front matter key that holds a text, with its text, lists joined with `, `. */
  fields: Record<string, string>;
}

/** The last conversion of the `limit` files converted last, newest first. */
export const recentFiles = (limit: number) => invoke<Conversion[]>("recent_files", { limit });

/** How many conversions used each profile, most used first. */
export const mostUsedProfiles = () => invoke<ProfileUse[]>("most_used_profiles");

/** Removes every conversion of `input` from the history. */
export const forgetFile = (input: string) => invoke<void>("forget_file", { input });

/** Moves the conversions of `from` to the file now at `to`. */
export const relocateFile = (from: string, to: string) => invoke<void>("relocate_file", { from, to });

/** Empties the history; the files stay on disk. */
export const clearHistory = () => invoke<void>("clear_history");

/** The pinned folders, in the order of the column. */
export const pinnedFolders = () => invoke<PinnedFolder[]>("pinned_folders");

/** Replaces the pinned folders. */
export const savePinnedFolders = (folders: PinnedFolder[]) =>
  invoke<void>("save_pinned_folders", { folders });

/** The state of each pinned folder, for the column badges. */
export const pinnedStates = () => invoke<FolderState[]>("pinned_states");

/** What the home page shows, read at once: the four lists of the window focus. */
export interface HomeSnapshot {
  recents: Conversion[];
  uses: ProfileUse[];
  folders: PinnedFolder[];
  states: FolderState[];
}

/** The recent files, the most used profiles, the pinned folders and their states, from one read. */
export const homeSnapshot = (limit: number) => invoke<HomeSnapshot>("home_snapshot", { limit });

/** One level of a pinned folder or of a folder inside one. */
export const listFolder = (dir: string) => invoke<Listing>("list_folder", { dir });

/** The title, author, date, profile and language a Markdown or Word file gives. */
export const documentSummary = (path: string) => invoke<DocumentSummary>("document_summary", { path });

/** Whether `path` is a folder. */
export const isFolder = (path: string) => invoke<boolean>("is_folder", { path });
