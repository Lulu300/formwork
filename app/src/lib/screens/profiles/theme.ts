// The theme part in the editor (V4-D12) without the UI: the value each setting shows, the
// accent swatches, the font menus, the texts and words of each language, the link
// between each language's Word and theme typography (4.2), and the summary of unsaved
// theme changes.

import type * as api from "$lib/api";
import type { MessageKey } from "$lib/i18n";
import { isMessageKey, t } from "$lib/i18n/current.svelte";
import { DEFAULT_THEME } from "$lib/parts";
import type { SelectOption } from "$lib/ui/Select.svelte";
import { plural } from "./shared";

/** The accent swatches offered besides the base theme's own colour. */
export const ACCENTS = ["#5E3A8C", "#1E5B4A", "#7A1F3D", "#B5541C", "#4F3F9A", "#2A353D"];

/** The deepest heading level a theme TOC lists. */
export const MAX_TOC_DEPTH = 6;

/** Whether `text` is an accent colour as a theme stores it: `#` and six hexadecimal digits. */
export const isAccent = (text: string) => /^#[0-9a-f]{6}$/i.test(text);

/** The built-in theme `part` starts from, as the catalog describes it. */
export function baseOf(part: api.ThemeRecord | undefined, catalog: api.ThemeCatalog | null): api.CatalogTheme | undefined {
  const id = part?.base ?? DEFAULT_THEME;
  return catalog?.themes.find((theme) => theme.id === id);
}

/** The swatches shown for a part whose base has the accent `own`: that one first, each colour once. */
export function swatches(own: string | undefined): string[] {
  const all = own ? [own, ...ACCENTS] : ACCENTS;
  return all.filter((colour, index) => all.findIndex((other) => same(other, colour)) === index);
}

/** Whether two accent colours are the same, whatever their case. */
export const same = (a: string | undefined, b: string | undefined) => (a ?? "").toLowerCase() === (b ?? "").toLowerCase();

/** The font menu options every menu of a computer shares, and the families they hold. */
export interface FontList {
  options: SelectOption[];
  families: Set<string>;
}

/**
 * The options of the font menus: the shipped families first, marked `shipped`, then those
 * of this computer. Computed once for all menus, which add their own current font with
 * `fontOptions`.
 */
export function fontList(shipped: string[], system: string[], shippedHint: string): FontList {
  const families = new Set(shipped);
  const options: SelectOption[] = shipped.map((family) => ({ value: family, label: family, hint: shippedHint }));
  for (const family of system) {
    if (families.has(family)) continue;
    families.add(family);
    options.push({ value: family, label: family });
  }
  return { options, families };
}

/**
 * The options of a font menu from the shared `list`, then `current` when it lists no such
 * family (a font set on another computer). The same array comes back when it does.
 */
export function fontOptions(list: FontList, current: string): SelectOption[] {
  if (!current || list.families.has(current)) return list.options;
  return [...list.options, { value: current, label: current }];
}

/** A text a theme writes in each language: its header, footer, notice, cover note or closing text. */
export type ThemeText = "header" | "footer" | "notice" | "cover_note" | "closing";

/** The texts of a theme a language can set, in the order the editor shows them. */
export const THEME_TEXTS: ThemeText[] = ["header", "footer", "notice", "cover_note", "closing"];

/** The texts that are prose: taken from another language, they read in that language. */
export const PROSE_TEXTS: ThemeText[] = ["cover_note", "closing"];

/** The text `which` the language `lang` shows: its own, else the family's; empty when neither sets one. */
export function textOf(family: api.ProfileFamily, lang: string, which: ThemeText): string {
  return family.variants[lang]?.theme?.[which] ?? family.theme?.[which] ?? "";
}

/**
 * Whether the language `lang` takes the text `which` from the default language: another
 * language without a text of its own, while the default language sets one. A text cleared
 * (`""`) is its own.
 */
export const inherits = (family: api.ProfileFamily, lang: string, which: ThemeText) =>
  lang !== family.default_lang && family.variants[lang]?.theme?.[which] === undefined && !!family.theme?.[which];

/**
 * What the empty field of the text `which` says in the language `lang`: the default
 * language's text it takes, as "As FR: {title}" (no tag of its own), that it is empty on
 * purpose, or an example.
 */
export function textPlaceholder(family: api.ProfileFamily, lang: string, which: ThemeText): string {
  if (inherits(family, lang, which)) {
    return t("appearance.asDefault", { lang: family.default_lang.toUpperCase(), text: family.theme?.[which] ?? "" });
  }
  return family.variants[lang]?.theme?.[which] === "" ? t("appearance.emptyHere") : t("appearance.textPlaceholder");
}

/**
 * Sets the text `which` of the language `lang` to `text`. The default language without
 * a text of its own sets the family's, which every language follows; another language
 * keeps its own text, dropped once it equals the family's. Clearing a text another
 * language takes from the family stores `""`: nothing in this language.
 */
export function setText(family: api.ProfileFamily, lang: string, which: ThemeText, text: string): void {
  const variant = family.variants[lang];
  if (!family.theme || !variant) return;
  const own = variant.theme?.[which] !== undefined;
  if (lang === family.default_lang && !own) {
    if (text) family.theme[which] = text;
    else delete family.theme[which];
    return;
  }
  const theme = { ...variant.theme };
  if (text === (family.theme[which] ?? "")) delete theme[which];
  else theme[which] = text;
  if (Object.keys(theme).length > 0) variant.theme = theme;
  else delete variant.theme;
}

/** Whether the language `lang` sets a theme text of its own. */
export const ownTexts = (family: api.ProfileFamily, lang: string) =>
  THEME_TEXTS.some((which) => family.variants[lang]?.theme?.[which] !== undefined);

/** Sets the theme of the variant `variant` to `theme`, or removes it when it sets nothing. */
function setVariantTheme(variant: api.Variant, theme: api.VariantTheme): void {
  if (Object.keys(theme).length > 0) variant.theme = theme;
  else delete variant.theme;
}

/**
 * Makes the PDF of the language `lang` come from the theme (`pdf: default`) or back from
 * the Word template: off removes the key, as the profile stores it.
 */
export function setThemePdf(family: api.ProfileFamily, lang: string, on: boolean): void {
  const variant = family.variants[lang];
  if (!variant) return;
  const { pdf: _dropped, ...rest } = variant.theme ?? {};
  setVariantTheme(variant, on ? { ...rest, pdf: "default" } : rest);
}

/** Drops the theme texts of the language `lang`: it takes the family's again. */
export function resetTexts(family: api.ProfileFamily, lang: string): void {
  const variant = family.variants[lang];
  if (!variant?.theme) return;
  const theme = { ...variant.theme };
  for (const which of THEME_TEXTS) delete theme[which];
  setVariantTheme(variant, theme);
}

/**
 * Gives the language `lang` the texts of the default language, as its own, to translate:
 * the ones it set itself are replaced. The default language is left as it is.
 */
export function copyTexts(family: api.ProfileFamily, lang: string): void {
  const variant = family.variants[lang];
  const from = family.variants[family.default_lang];
  if (!variant || !family.theme || lang === family.default_lang) return;
  const theme = { ...variant.theme };
  for (const which of THEME_TEXTS) {
    const text = from?.theme?.[which] ?? family.theme[which];
    if (text === undefined) delete theme[which];
    else theme[which] = text;
  }
  setVariantTheme(variant, theme);
}

/** The theme without the texts and words, for a language added as a copy of another. */
export function withoutTexts(theme: api.VariantTheme | undefined): api.VariantTheme | undefined {
  if (!theme) return undefined;
  const rest = { ...theme };
  for (const which of THEME_TEXTS) delete rest[which];
  delete rest.words;
  return Object.keys(rest).length > 0 ? rest : undefined;
}

/** The words the language `lang` changes: each word key with its text. */
export const ownWords = (family: api.ProfileFamily, lang: string): Record<string, string> =>
  family.variants[lang]?.theme?.words ?? {};

/**
 * Sets the words the language `lang` changes to `words`, without the empty ones and those
 * equal to the language's built-in word in `builtIn`, as the profile stores them.
 */
export function setWords(
  family: api.ProfileFamily,
  lang: string,
  words: Record<string, string>,
  builtIn: Record<string, string>,
): void {
  const variant = family.variants[lang];
  if (!variant) return;
  const kept = Object.fromEntries(Object.entries(words).filter(([key, text]) => text !== "" && text !== builtIn[key]));
  const { words: _before, ...rest } = variant.theme ?? {};
  setVariantTheme(variant, Object.keys(kept).length > 0 ? { ...rest, words: kept } : rest);
}

/** The 26 theme words in the groups the words window shows, each group with its title. */
export const WORD_GROUPS: { title: MessageKey; keys: string[] }[] = [
  { title: "words.group.alerts", keys: ["note", "tip", "important", "warning", "caution"] },
  { title: "words.group.contents", keys: ["contents", "on-this-page", "footnotes", "back-to-text"] },
  {
    title: "words.group.cover",
    keys: ["abstract", "history", "version", "date", "author", "authors", "status", "changes", "draft"],
  },
  { title: "words.group.memo", keys: ["memo", "to", "from", "subject"] },
  { title: "words.group.other", keys: ["specification", "figure", "page", "of"] },
];

/** The plain label of a theme word, in the UI language: where it shows. The key itself when unknown. */
export function wordLabel(key: string): string {
  const id = `words.${key}`;
  return isMessageKey(id) ? t(id) : key;
}

/** `words` without the word `key`: it is back to the default word. */
export function resetWord(words: Record<string, string>, key: string): Record<string, string> {
  const { [key]: _gone, ...rest } = words;
  return rest;
}

/** How many words of `words` differ from the built-in words `builtIn` of the language: those the profile would store. */
export const changedWords = (words: Record<string, string>, builtIn: Record<string, string>) =>
  Object.entries(words).filter(([key, text]) => text !== "" && text !== builtIn[key]).length;

/** How many of the five texts the language `lang` sets itself, and how many it takes from the default language. */
export function textCounts(family: api.ProfileFamily, lang: string): { own: number; inherited: number } {
  const inherited = THEME_TEXTS.filter((which) => inherits(family, lang, which)).length;
  const own = THEME_TEXTS.filter((which) =>
    lang === family.default_lang
      ? textOf(family, lang, which) !== ""
      : family.variants[lang]?.theme?.[which] !== undefined,
  ).length;
  return { own, inherited };
}

/**
 * The state of the theme texts and words of the language `lang`, for its card: "Texts: 3/5,
 * 2 as FR · Words: built in, 2 changed". `builtIn` tells whether the language has built-in
 * words; without them the theme writes English (SMP-19).
 */
export function themeLine(family: api.ProfileFamily, lang: string, builtIn: boolean): string {
  const { own, inherited } = textCounts(family, lang);
  const changed = Object.keys(ownWords(family, lang)).length;
  const words = [
    t(builtIn ? "card.wordsBuiltIn" : "card.wordsEnglish"),
    ...(changed > 0 ? [plural(changed, "card.wordsChangedOne", "card.wordsChangedOther")] : []),
  ].join(", ");
  const texts = [
    t("card.textsCount", { own, total: THEME_TEXTS.length }),
    ...(inherited > 0 ? [t("card.textsInherited", { count: inherited, lang: family.default_lang.toUpperCase() })] : []),
  ].join(", ");
  return t("card.state", { texts, words });
}

/** `part` without the records that set nothing, as the profile stores it. */
export function pruned(part: api.ThemeRecord): api.ThemeRecord {
  const out: api.ThemeRecord = { ...part };
  for (const key of ["fonts", "toc", "html", "custom"] as const) {
    const record = out[key];
    if (record && Object.values(record).every((value) => value === undefined)) delete out[key];
  }
  return out;
}

/**
 * Gives a variant whose own texts and words the edit removed an empty override: the
 * save reads an override that sets nothing as "unset" and removes the installed one,
 * which a variant without the key would keep (`VariantTheme::over`).
 */
export function clearedTexts(saved: api.ProfileFamily, edited: api.ProfileFamily): void {
  for (const [lang, variant] of Object.entries(edited.variants)) {
    if (!variant.theme && saved.variants[lang]?.theme) variant.theme = {};
  }
}

/**
 * `rules` with every rule turned off (`enabled: false`) or back on; on removes the key, the
 * default. The individual rules stay as they are, so turning them on again loses nothing.
 */
export function withTypographyEnabled(rules: api.Typography, on: boolean): api.Typography {
  const { enabled: _dropped, ...rest } = rules;
  return on ? rest : { ...rest, enabled: false };
}

/** The typography rules the Typographie section edits, in its order. */
export const TYPOGRAPHY_RULES = [
  "space_before",
  "quotes",
  "apostrophe",
  "ellipsis",
  "em_dash",
  "dates",
  "numbers",
  "hyphenation",
] as const;

/** A typography rule the Typographie section edits. */
export type TypographyRule = (typeof TYPOGRAPHY_RULES)[number];

/**
 * Whether the theme outputs of `variant` follow its Word typography: linked, the default,
 * while its theme has no `typography` of its own.
 */
export const typographyLinked = (variant: api.Variant | undefined) => variant?.theme?.typography === undefined;

/** Unlinks the theme typography of `variant`: it gets a copy of the Word rules, so nothing changes yet. */
export function unlinkTypography(variant: api.Variant): void {
  variant.theme = { ...variant.theme, typography: { ...variant.typography } };
}

/** Relinks the theme typography of `variant` to Word: the theme's own rules go. */
export function relinkTypography(variant: api.Variant): void {
  if (!variant.theme) return;
  const { typography: _own, ...rest } = variant.theme;
  if (Object.keys(rest).length > 0) variant.theme = rest;
  else delete variant.theme;
}

/** A rule whose value differs between Word and the theme of a language. */
export interface RuleDifference {
  rule: TypographyRule;
  word: unknown;
  theme: unknown;
}

/**
 * The rules whose value differs between the Word and theme typography of `variant`, a
 * rule unset taking the language default in `defaults`. None while they are linked.
 */
export function typographyDifferences(
  variant: api.Variant | undefined,
  defaults: api.Typography | null,
): RuleDifference[] {
  const own = variant?.theme?.typography;
  if (!variant || own === undefined) return [];
  const valueIn = (rules: api.Typography | undefined, rule: TypographyRule) => rules?.[rule] ?? defaults?.[rule];
  return TYPOGRAPHY_RULES.map((rule) => ({ rule, word: valueIn(variant.typography, rule), theme: valueIn(own, rule) })).filter(
    (difference) => difference.word !== difference.theme,
  );
}

/** A theme change in the summary shown before leaving the editor. */
export type ThemeChange = { kind: "theme" } | { kind: "themeText" | "themeWords" | "themeTypography" | "themePdf"; lang: string };

/** What differs in the theme part between the profile as saved and as edited. */
export function themeChanges(saved: api.ProfileFamily, edited: api.ProfileFamily): ThemeChange[] {
  const out: ThemeChange[] = [];
  const json = (value: unknown) => JSON.stringify(value ?? null);
  if (json(saved.theme && pruned(saved.theme)) !== json(edited.theme && pruned(edited.theme))) out.push({ kind: "theme" });
  for (const [lang, after] of Object.entries(edited.variants)) {
    const before = saved.variants[lang];
    if (!before) continue;
    const texts = (theme: api.VariantTheme | undefined) => json(THEME_TEXTS.map((which) => theme?.[which]));
    if (texts(before.theme) !== texts(after.theme)) out.push({ kind: "themeText", lang });
    if (json(before.theme?.words) !== json(after.theme?.words)) out.push({ kind: "themeWords", lang });
    if (json(before.theme?.typography) !== json(after.theme?.typography)) out.push({ kind: "themeTypography", lang });
    if (before.theme?.pdf !== after.theme?.pdf) out.push({ kind: "themePdf", lang });
  }
  return out;
}

/** Where the Word template of a language added to a profile with a theme comes from. */
export type TemplateChoice = { kind: "copy" } | { kind: "file"; file: string } | { kind: "none" };

/** The file name a theme file of the package shows, e.g. `logo.svg` for `theme/logo.svg`. */
export const themeFileName = (path: string | undefined) => path?.slice(path.lastIndexOf("/") + 1) ?? "";

/** The extensions of a logo picture. */
export const LOGO_EXTENSIONS = ["svg", "png", "jpg", "jpeg"];
