// The logic of the "Textes du modèle" window (4.7, SPEC §14, §10), apart from the UI: a
// fixed text as pieces of text and tokens that an edit keeps (TPL-32), the groups of the
// list, the places of the profile a line also renames (TPL-35), the language an original
// is in, and the edits and warnings of each line.

import type * as api from "$lib/api";
import type { MessageKey } from "$lib/i18n";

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
export function tokensOf(text: string): string[] | null {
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
  texts: api.TemplateText[];
}

/** The order of the parts in the list; the headers and footers then follow their number. */
const PART_ORDER: api.TextPart[] = ["cover", "toc", "version_table", "header", "footer"];

/** The number of the header or footer a text is in, from its id (`footer2:0` → 2); 0 for the others. */
const partNumber = (text: api.TemplateText) => Number(/^(?:header|footer)(\d+):/.exec(text.id)?.[1] ?? 0);

/**
 * The texts in groups by part: Page de garde, Table des matières, Tableau des versions,
 * then each header and footer by its number ("En-tête 1"), each in template order.
 */
export function textGroups(texts: api.TemplateText[], t: Translate): TextGroup[] {
  const titles: Record<api.TextPart, MessageKey> = {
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

/** A place of the profile that a line also renames when edited (TPL-35). */
export type Rename = { kind: "column" } | { kind: "group"; field: string } | { kind: "option"; field: string };

/** Two labels the engine takes as the same: case and outer spaces aside. */
const same = (a: string, b: string) => a.trim().toLowerCase() === b.trim().toLowerCase();

/**
 * The places of the variant that editing the line `text` also renames, worked out from its
 * fields (TPL-35): a cell of the version table's header row, the label of a checkbox group
 * a `choice:` target names (before the first box, without its colon), and a label after a
 * box that is one of a `choice:` field's options. Fields are named by their key.
 */
export function renames(text: api.TemplateText, variant: api.Variant): Rename[] {
  if (text.part === "version_table") return variant.version_table ? [{ kind: "column" }] : [];
  const parts = segments(text.text) ?? [];
  const choices = Object.entries(variant.fields).filter(([, field]) => field.target?.startsWith("choice:"));
  const found: Rename[] = [];
  // The label of a group: the text before its first box, or a line of its own.
  const box = parts.findIndex((part) => part.kind === "token" && part.token === "checkbox");
  const before = plainText(joined(box < 0 ? parts : parts.slice(0, box))).replace(/\s*:$/, "");
  const group = choices.find(([, field]) => same(field.target?.slice("choice:".length) ?? "", before));
  if (before && group) found.push({ kind: "group", field: group[0] });
  // The label after each box.
  for (const [index, part] of parts.entries()) {
    const after = parts[index + 1];
    if (part.kind !== "token" || part.token !== "checkbox" || after?.kind !== "text") continue;
    const option = choices.find(([, field]) => (field.options ?? []).some((label) => same(label, after.text)));
    if (option && !found.some((rename) => rename.kind === "option")) found.push({ kind: "option", field: option[0] });
  }
  return found;
}

/** Whether the line can go back to its original: there is one, with the same tokens. */
export function canRevert(text: api.TemplateText): boolean {
  if (text.original === null) return false;
  return lostTokens(text.text, text.original) === null;
}

/** The edits of `drafts` (new texts by id) that change their line, in list order. */
export function editsOf(texts: api.TemplateText[], drafts: Record<string, string>): api.TextEdit[] {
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
export function warningsByText(warnings: api.Warning[], ids: string[]): Record<string, api.Warning[]> {
  const byText: Record<string, api.Warning[]> = {};
  for (const warning of warnings) (byText[lineNamed(warning.message, ids)] ??= []).push(warning);
  return byText;
}

/** The plain texts of a list's originals, by id: what tells which languages share an original. */
const originals = (texts: api.TemplateText[]) =>
  new Map(texts.flatMap((text) => (text.original === null ? [] : [[text.id, plainText(text.original)] as const])));

/** How many lines of a list read as their original: those still untranslated after a copy. */
const unchanged = (texts: api.TemplateText[]) =>
  texts.filter((text) => text.original !== null && plainText(text.original) === plainText(text.text)).length;

/**
 * The language whose template the variant `lang` was copied from (TPL-36), so its original
 * is named by it ("Original (FR)"): the other language, among `others` (texts by
 * language), with the same original. A copy has the source's original, so both share it;
 * the source is then the one more of whose lines still read as it, else the default
 * language. `null` when no other language shares it.
 */
export function copiedFrom(
  lang: string,
  texts: api.TemplateText[],
  others: Record<string, api.TemplateText[]>,
  defaultLang: string,
): string | null {
  const own = originals(texts);
  if (own.size === 0) return null;
  const sharing = Object.entries(others).filter(([other, list]) => {
    if (other === lang) return false;
    const theirs = originals(list);
    return theirs.size === own.size && [...own].every(([id, text]) => theirs.get(id) === text);
  });
  const ranked = sharing
    .map(([other, list]) => ({ other, kept: unchanged(list) }))
    .filter(({ other, kept }) => kept > unchanged(texts) || (kept === unchanged(texts) && other === defaultLang));
  return ranked.toSorted((a, b) => b.kept - a.kept)[0]?.other ?? null;
}
