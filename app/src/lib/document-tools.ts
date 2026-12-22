// The document tools of the work screen (WP-187b): the new version's author, the rows of
// the version history editor, and the front matter keys that are not profile fields
// (`author`, `toc`), sent with the other values of a conversion (SPEC §6.2, FMT-06).

import type { FormField, HistoryEntry, LanguageSource } from "./api/documents";
import type { HistoryColumn, ProfileField, VersionTable } from "./api/profile";
import { valueLines } from "./form-values";
import type { MessageKey } from "./i18n/format";

/** Every key of a history entry, in the order the CLI writes them. */
const ALL_COLUMNS: HistoryColumn[] = ["version", "date", "author", "changes"];

/**
 * Compares two versions part by part as numbers (`1.10` > `1.9`), as the engine finds the
 * document's version (FMT-10); a part that is no number compares as text.
 */
export function compareVersions(a: string, b: string): number {
  const parts = (version: string) => version.trim().split(/[.\-_]/);
  const left = parts(a);
  const right = parts(b);
  for (let index = 0; index < Math.max(left.length, right.length); index += 1) {
    const [x, y] = [left[index] ?? "0", right[index] ?? "0"];
    const [m, n] = [Number(x), Number(y)];
    const order = Number.isFinite(m) && Number.isFinite(n) ? m - n : x.localeCompare(y);
    if (order !== 0) return Math.sign(order);
  }
  return 0;
}

/** The newest entry of a history: the one with the highest version, the later one written on a tie (FMT-10). */
export function newestEntry(history: HistoryEntry[]): HistoryEntry | undefined {
  return history.reduce<HistoryEntry | undefined>(
    (newest, entry) => (!newest || compareVersions(entry.version, newest.version) >= 0 ? entry : newest),
    undefined,
  );
}

/** The author a new version starts with: the newest history entry's, else the first front matter author. */
export function nextAuthor(history: HistoryEntry[], authors: string[]): string {
  return newestEntry(history)?.author?.trim() || authors[0] || "";
}

/**
 * The keys the history editor shows: the columns of the profile's version table, version
 * and date always; every key when the variant has no version table. The other keys of an
 * entry are kept as they are (TPL-37).
 */
export function historyColumns(table: VersionTable | undefined): HistoryColumn[] {
  if (!table) return ALL_COLUMNS;
  return ALL_COLUMNS.filter((column) => column === "version" || column === "date" || table.columns.includes(column));
}

/** A row of the history editor: the texts of the keys it shows, and the entry it edits. */
export interface HistoryRow {
  version: string;
  date: string;
  author: string;
  changes: string;
  /** The entry as the document has it; absent for a row added in the editor. */
  entry?: HistoryEntry;
}

/** The rows of the history editor for `history`, empty texts for the keys an entry lacks. */
export function historyRows(history: HistoryEntry[]): HistoryRow[] {
  return history.map((entry) => ({
    version: entry.version,
    date: entry.date,
    author: entry.author ?? "",
    changes: entry.changes ?? "",
    entry,
  }));
}

/** A new row of the history editor: today, and the author a new version would take. */
export function newRow(today: string, author: string): HistoryRow {
  return { version: "", date: today, author, changes: "" };
}

/**
 * The history the editor saves, in the rows' order: the keys of `columns` as edited and
 * trimmed, an empty author or note left out; the keys the editor does not show as each
 * entry had them (TPL-37).
 */
export function historyEntries(rows: HistoryRow[], columns: HistoryColumn[]): HistoryEntry[] {
  const edited = (row: HistoryRow, key: "author" | "changes") =>
    columns.includes(key) ? row[key].trim() || null : (row.entry?.[key] ?? null);
  return rows.map((row) => ({
    version: row.version.trim(),
    date: row.date.trim(),
    author: edited(row, "author"),
    changes: edited(row, "changes"),
  }));
}

/**
 * The history editor after a refused save: the file's new history when the file changed
 * since the rows were read from `from` (ENC-06), else the rows as the user edited them,
 * e.g. for a read-only file.
 */
export function afterRefusal(
  rows: HistoryRow[],
  from: string,
  fresh: { history: HistoryEntry[]; hash: string } | null,
): { rows: HistoryRow[]; from: string } {
  return fresh && fresh.hash !== from ? { rows: historyRows(fresh.history), from: fresh.hash } : { rows, from };
}

/** The rows with no version, which the engine cannot read back: the editor saves none until they have one. */
export function rowsWithoutVersion(rows: HistoryRow[]): number[] {
  return rows.flatMap((row, index) => (row.version.trim() ? [] : [index]));
}

/** A window over the work screen that reads or edits the document (WP-187b). */
export type DocumentTool = "version" | "history" | "check" | "info";

/** The value of the table of contents switch: the front matter `toc`, or none set. */
type TocChoice = "" | "true" | "false";

/** The front matter keys outside the profile fields, as the form shows them. */
export interface DocumentKeys {
  /** The authors, one per line (FMT-06). */
  author: string;
  toc: TocChoice;
}

/** What the form shows for the keys outside the profile fields of a document. */
export function documentKeys(form: { author: string[]; toc: boolean | null }): DocumentKeys {
  return { author: form.author.join("\n"), toc: form.toc === null ? "" : form.toc ? "true" : "false" };
}

/**
 * The keys after the document was read again: those the user changed stay, the others take
 * the document's new values, as the fields do.
 */
export function reloadedKeys(previous: DocumentKeys | null, loaded: DocumentKeys, keys: DocumentKeys): DocumentKeys {
  if (!previous) return loaded;
  return {
    author: keys.author === previous.author ? loaded.author : keys.author,
    toc: keys.toc === previous.toc ? loaded.toc : keys.toc,
  };
}

/**
 * Whether a field of the form reads `key` from the front matter: its own key, or the key
 * its `source` names. Such a key is filled through that field, not apart.
 */
export function readsKey(fields: FormField[], profileFields: Record<string, ProfileField> | undefined, key: string): boolean {
  return fields.some((field) => (profileFields?.[field.key]?.source ?? field.key) === key);
}

/**
 * The explicit values a conversion sends for the keys outside the profile fields: those
 * changed from what the document holds. Several authors go one per line and are written
 * back as a list (FMT-06); cleared, they go as an empty value, which removes `author`.
 * `withAuthor` is false when a field fills the author already. The table of contents is
 * `true` or `false`, written as chosen.
 */
export function keyValues(loaded: DocumentKeys, keys: DocumentKeys, withAuthor: boolean): Record<string, string> {
  const values: Record<string, string> = {};
  const authors = valueLines(keys.author)
    .map((line) => line.trim())
    .join("\n");
  if (withAuthor && authors !== valueLines(loaded.author).join("\n")) values.author = authors;
  if (keys.toc && keys.toc !== loaded.toc) values.toc = keys.toc;
  return values;
}

/** Where a document's language comes from, in words, as `formwork info` says it. */
export function languageSource(source: LanguageSource): MessageKey {
  const keys: Record<LanguageSource, MessageKey> = {
    front_matter: "info.fromFrontMatter",
    variant: "info.fromVariant",
    proofing: "info.fromProofing",
    guess: "info.fromGuess",
  };
  return keys[source];
}
