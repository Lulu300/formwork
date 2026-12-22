// Commands on a document before its conversion: form, checks, front matter and language.

import { invoke } from "@tauri-apps/api/core";

import type { WordEngine } from "./convert";
import type { Join } from "./profile";
import type { Output, Warning } from "./results";

/** One field of the metadata form (`formwork_ops::FormField`). */
export interface FormField {
  key: string;
  required: boolean;
  /**
   * The document value; for a title field, the title the conversion uses, the leading `# Heading` included (HDG-05);
   * for a choice written in another language, the option it checks (TPL-22).
   */
  value: string | null;
  format: string | null;
  default: string | null;
  /** The values to pick from: a checkbox group, a drop-down list, or a list for another place. */
  options: string[];
  /** The field holds several values: `value` and its explicit value have one per line (TPL-41). */
  multiple: boolean;
  /** How the document shows the values of a `multiple` field. */
  join: Join;
  /** The field fills a place of the Word document; one without reaches only the theme outputs. */
  word: boolean;
}

/** One entry of the front matter `history`, a row of the version table (`formwork_core::front_matter::HistoryEntry`). */
export interface HistoryEntry {
  version: string;
  /** As written: ISO, or a form the engine reads (FMT-07). */
  date: string;
  author: string | null;
  changes: string | null;
}

/** The metadata form of a Markdown file (`formwork_ops::Form`). */
export interface Form {
  profile: string;
  fields: FormField[];
  /** The authors of the front matter, one per item, written as one name or a list (FMT-06). */
  author: string[];
  /** The front matter `toc`; `null` when the key is absent. */
  toc: boolean | null;
  /** The front matter `lang`, as written; `null` when absent. */
  lang: string | null;
  /** The `history` entries, in the order written. */
  history: HistoryEntry[];
  /** The SHA-256 of the file's text as read for this form: an edit made from it passes it as `expected` (ENC-06). */
  hash: string;
}

/** What a new version records (`formwork_ops::BumpRequest`, `formwork version bump`). */
export interface BumpRequest {
  /** The change note of the history entry. */
  changes: string;
  /** Increment the major part: `1.04` → `2.00`. */
  major: boolean;
  /** The author of the change; the first front matter author when absent. */
  author?: string;
}

/** What the version history editor saves (`formwork_ops::DocumentEdit`); a key left out stays as it is. */
export interface DocumentEdit {
  /** The whole history; an empty one removes the key. */
  history?: HistoryEntry[];
  /** The authors, one per item. */
  author?: string[];
  toc?: boolean;
  /** The `hash` of the form the edit was made from: a file changed since is left as it is, and the edit fails (ENC-06). */
  expected?: string;
}

/** The metadata form of a Markdown file, for `profile` or the document's profile, in the variant `lang` or the document's. */
export const form = (input: string, profile?: string, lang?: string) =>
  invoke<Form>("form", { input, profile, lang });

/** The warnings `formwork check` gives a Markdown file, each with its line when it has one. */
export const checkFile = (input: string) => invoke<Warning[]>("check_file", { input });

/** Gives a Markdown file its next version with a history entry (`formwork version bump`): the new version. */
export const bumpVersion = (input: string, request: BumpRequest) =>
  invoke<Output<string>>("bump_version", { input, request });

/** Sets the history, the authors or `toc` of a Markdown file, keeping the rest as written (FMT-09). */
export const editDocument = (input: string, edit: DocumentEdit) =>
  invoke<Output<null>>("edit_document", { input, edit });

/** What a document asks of its conversion (`formwork_ops::DocumentChoice`). */
export interface DocumentChoice {
  /** The profile it names, installed or not. */
  profile: string | null;
  /** The built-in theme its front matter names (`formwork: theme`); Markdown only. */
  theme: string | null;
  /** Where its front matter asks the PDF to come from (`formwork: pdf`, `pdf_engine`); Markdown only. */
  pdf: "word" | "theme" | null;
  /** The Word engine its front matter names (`formwork: pdf_engine`); Markdown only. */
  pdf_engine: WordEngine | null;
  /** Formulas on or off (`formwork: math`); Markdown only. */
  math?: boolean;
  /** Mermaid diagrams on or off (`formwork: mermaid`); Markdown only. */
  mermaid?: boolean;
}

/** The profile, built-in theme and PDF source a document asks for. */
export const documentChoice = (input: string) => invoke<DocumentChoice>("document_choice", { input });

/** Where the language of a document comes from (`formwork_ops::LanguageSource`), most reliable first. */
export type LanguageSource = "front_matter" | "variant" | "proofing" | "guess";

/** The language of a document (`formwork_ops::DetectedLanguage`). */
export interface DetectedLanguage {
  /** e.g. `fr-FR` as a front matter writes it, or `fr`. */
  lang: string;
  /** `guess` comes from the text and may be wrong. */
  source: LanguageSource;
}

/** The language of a `.md` or `.docx` file; `null` when nothing tells. */
export const detectLanguage = (input: string) =>
  invoke<DetectedLanguage | null>("detect_language", { input });

/** Writes the Markdown starter of a profile variant to `out`, replacing a file there; returns its path. */
export const newDocument = (id: string, lang: string, out: string) =>
  invoke<Output<string>>("new_document", { id, lang, out });
