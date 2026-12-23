// The logic of the "Textes du modèle" window (4.7, SPEC §14, §10), apart from the UI: a
// fixed text as pieces of text and tokens that an edit keeps (TPL-32), the groups of the
// list, the places of the profile a line also renames (TPL-35), and the edits and warnings of each line.

import type { Warning } from "#lib/api/results.ts";
import type { TemplateText, TextEdit, TextPart } from "#lib/api/templates.ts";
import type { MessageKey } from "#lib/i18n/index.ts";

/** A translation function, as `t` of the UI. */
type Translate = (key: MessageKey, params?: Record<string, string | number>) => string;

/**
 * A piece of a fixed text: text the user edits, or what an edit keeps in place: a token
 * (`PAGE`, a field key) and, since a line edits as one line, a tab or a line break.
 */
export type Segment = { kind: "text"; text: string } | { kind: "token"; token: string } | { kind: "tab" | "break" };

/**
 * The segments of `text` as the engine lists it: `{name}` is a token, `{{` and `}}` are
 * braces; tabs and line breaks are segments of their own. Text segments surround every
 * other one, empty where nothing is typed, so the user can type before, between and after
 * them. `null` when a brace is not closed.
 */
export function segments(text: string): Segment[] | null {
  const parts: Segment[] = [{ kind: "text", text: "" }];
  const add = (segment: Segment) => {
    parts.push(segment, { kind: "text", text: "" });
  };
  const type = (char: string) => {
    const last = parts[parts.length - 1];
    if (last.kind === "text") last.text += char;
  };
  for (let at = 0; at < text.length; at++) {
    const char = text[at];
    const next = text[at + 1];
    if ((char === "{" && next === "{") || (char === "}" && next === "}")) {
      type(char);
      at++;
    } else if (char === "{") {
      const end = text.indexOf("}", at);
      const token = text.slice(at + 1, end);
      if (end < 0 || token === "" || token.includes("{")) return null;
      add({ kind: "token", token });
      at = end;
    } else if (char === "}") {
      return null;
    } else if (char === "\t" || char === "\n") {
      add({ kind: char === "\t" ? "tab" : "break" });
    } else {
      type(char);
    }
  }
  return parts;
}

/** The fixed text of `parts`, as the engine reads it: braces doubled, tokens in braces. */
export function joined(parts: Segment[]): string {
  return parts
    .map((part) => {
      switch (part.kind) {
        case "text":
          return part.text.replaceAll("{", "{{").replaceAll("}", "}}");
        case "token":
          return `{${part.token}}`;
        case "tab":
          return "\t";
        case "break":
          return "\n";
      }
    })
    .join("");
}

/** The tokens of `text`, in order; `null` when a brace is not closed. */
function tokensOf(text: string): string[] | null {
  const parts = segments(text);
  return parts && parts.flatMap((part) => (part.kind === "token" ? [part.token] : []));
}

/**
 * Whether `next` keeps the tokens of `current`, each once and in the same order (TPL-32):
 * `null` when it does, else the tokens it must keep, as `{name}`.
 */
export function lostTokens(current: string, next: string): string[] | null {
  const kept = tokensOf(current) ?? [];
  const now = tokensOf(next);
  if (now && now.length === kept.length && now.every((token, index) => token === kept[index])) return null;
  return kept.map((token) => `{${token}}`);
}

/** The plain text of a line: its text segments, without tokens, tabs and breaks. */
export const plainText = (text: string) =>
  (segments(text) ?? [])
    .flatMap((part) => (part.kind === "text" ? [part.text] : []))
    .join(" ")
    .replace(/\s+/g, " ")
    .trim();

const TOKEN_NAMES: Record<string, MessageKey> = {
  PAGE: "texts.tokenPage",
  NUMPAGES: "texts.tokenPages",
  SECTIONPAGES: "texts.tokenSectionPages",
  control: "texts.tokenControl",
  checkbox: "texts.tokenCheckbox",
  picture: "texts.tokenPicture",
  note: "texts.tokenNote",
  break: "texts.tokenBreak",
  tab: "texts.tokenTab",
  equation: "texts.tokenEquation",
  symbol: "texts.tokenSymbol",
};

/**
 * The name a token shows in its chip: a field by its label (`labels`, by key), a known
 * Word field or item in the UI language (`{PAGE}` reads "N° de page"), another Word field
 * by its type.
 */
export function tokenName(token: string, labels: Record<string, string>, t: Translate): string {
  return labels[token] ?? (TOKEN_NAMES[token] ? t(TOKEN_NAMES[token]) : token);
}

/** A group of the list: a part of the template and its lines, in template order. */
export interface TextGroup {
  /** `cover`, `toc`, `version_table`, `header1`, `footer2`… */
  key: string;
  title: string;
  texts: TemplateText[];
}

/** The order of the parts in the list; the headers and footers then follow their number. */
const PART_ORDER: TextPart[] = ["cover", "toc", "version_table", "header", "footer"];

/** The number of the header or footer a text is in, from its id (`footer2:0` → 2); 0 for the others. */
const partNumber = (text: TemplateText) => Number(/^(?:header|footer)(\d+):/.exec(text.id)?.[1] ?? 0);

/**
 * The texts in groups by part: Page de garde, Table des matières, Tableau des versions,
 * then each header and footer by its number ("En-tête 1"), each in template order.
 */
export function textGroups(texts: TemplateText[], t: Translate): TextGroup[] {
  const titles: Record<TextPart, MessageKey> = {
    cover: "texts.partCover",
    toc: "texts.partToc",
    version_table: "texts.partVersions",
    header: "texts.partHeader",
    footer: "texts.partFooter",
  };
  const groups = new Map<string, TextGroup>();
  const ordered = texts.toSorted(
    (a, b) => PART_ORDER.indexOf(a.part) - PART_ORDER.indexOf(b.part) || partNumber(a) - partNumber(b),
  );
  for (const text of ordered) {
    const number = partNumber(text);
    const key = number > 0 ? `${text.part}${number}` : text.part;
    let group = groups.get(key);
    if (!group) {
      group = { key, title: t(titles[text.part], { n: number }), texts: [] };
      groups.set(key, group);
    }
    group.texts.push(text);
  }
  return [...groups.values()];
}

/**
 * What editing the line also renames in the profile (TPL-35), as the listing flags it: the
 * version table's header (`version_table.header`) or the `choice:` field whose group label or
 * option label it holds (`choice:<field key>`); `null` when it renames nothing.
 */
export type Rename = { kind: "column" } | { kind: "choice"; field: string };

export function renamed(text: TemplateText): Rename | null {
  if (!text.renames) return null;
  return text.renames === "version_table.header"
    ? { kind: "column" }
    : { kind: "choice", field: text.renames.slice("choice:".length) };
}

/** Whether the line can go back to its original: there is one, with the same tokens. */
export function canRevert(text: TemplateText): boolean {
  if (text.original === null) return false;
  return lostTokens(text.text, text.original) === null;
}

/** The edits of `drafts` (new texts by id) that change their line, in list order. */
export function editsOf(texts: TemplateText[], drafts: Record<string, string>): TextEdit[] {
  return texts.flatMap((text) => {
    const draft = drafts[text.id];
    return draft !== undefined && draft !== text.text ? [{ id: text.id, text: draft }] : [];
  });
}

/** The id among `ids` of the line a message names (`Texte document:3 : …`); `""` when it names none. */
export function lineNamed(message: string, ids: string[]): string {
  // An id is a word of the message, maybe followed by a colon (`text document:3: …`), so
  // `document:3` is not `document:31`.
  const words = message.split(/\s+/).map((word) => word.replace(/[:,;.]+$/, ""));
  return ids.find((id) => words.includes(id)) ?? "";
}

/** The warnings of an edit, by the id of the line they name; the others under `""`, for the top of the window. */
export function warningsByText(warnings: Warning[], ids: string[]): Record<string, Warning[]> {
  const byText: Record<string, Warning[]> = {};
  for (const warning of warnings) (byText[lineNamed(warning.message, ids)] ??= []).push(warning);
  return byText;
}
