// The theme part in the editor (V4-D12) without the UI: the value each setting shows, the
// accent swatches, the font menus, the header and footer text of each language, the link
// between each language's Word and theme typography (4.2), and the summary of unsaved
// theme changes.

import type * as api from "$lib/api";
import { DEFAULT_THEME } from "$lib/parts";
import type { SelectOption } from "$lib/ui/Select.svelte";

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

/**
 * The options of a font menu: the shipped families first, marked `shipped`, then those of
 * this computer, then `current` when neither lists it (a font set on another computer).
 */
export function fontOptions(shipped: string[], system: string[], current: string, shippedHint: string): SelectOption[] {
  const options: SelectOption[] = shipped.map((family) => ({ value: family, label: family, hint: shippedHint }));
  for (const family of system) {
    if (!shipped.includes(family)) options.push({ value: family, label: family });
  }
  if (current && !options.some((option) => option.value === current)) options.push({ value: current, label: current });
  return options;
}

/** A header or a footer of a theme. */
export type ThemeText = "header" | "footer";

/** The text `which` the language `lang` shows: its own, else the family's; empty when neither sets one. */
export function textOf(family: api.ProfileFamily, lang: string, which: ThemeText): string {
  return family.variants[lang]?.theme?.[which] ?? family.theme?.[which] ?? "";
}

/**
 * Sets the text `which` of the language `lang` to `text`. The default language without
 * a text of its own sets the family's, which every language follows; another language
 * keeps its own text, dropped once it equals the family's.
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

/** The texts of a theme a language can set: its header and footer. */
const THEME_TEXTS: ThemeText[] = ["header", "footer"];

/** Whether the language `lang` sets a theme text of its own. */
export const ownTexts = (family: api.ProfileFamily, lang: string) =>
  THEME_TEXTS.some((which) => family.variants[lang]?.theme?.[which] !== undefined);

/** Drops the theme texts of the language `lang`: it takes the family's again. */
export function resetTexts(family: api.ProfileFamily, lang: string): void {
  const variant = family.variants[lang];
  if (!variant?.theme) return;
  const theme = { ...variant.theme };
  for (const which of THEME_TEXTS) delete theme[which];
  if (Object.keys(theme).length > 0) variant.theme = theme;
  else delete variant.theme;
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
 * Gives a variant whose own header and footer the edit removed an empty override: the
 * save reads an override that sets nothing as "unset" and removes the installed one,
 * which a variant without the key would keep (`VariantTheme::over`).
 */
export function clearedTexts(saved: api.ProfileFamily, edited: api.ProfileFamily): void {
  for (const [lang, variant] of Object.entries(edited.variants)) {
    if (!variant.theme && saved.variants[lang]?.theme) variant.theme = {};
  }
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
export type ThemeChange = { kind: "theme" } | { kind: "themeText" | "themeTypography"; lang: string };

/** What differs in the theme part between the profile as saved and as edited. */
export function themeChanges(saved: api.ProfileFamily, edited: api.ProfileFamily): ThemeChange[] {
  const out: ThemeChange[] = [];
  const json = (value: unknown) => JSON.stringify(value ?? null);
  if (json(saved.theme && pruned(saved.theme)) !== json(edited.theme && pruned(edited.theme))) out.push({ kind: "theme" });
  for (const [lang, after] of Object.entries(edited.variants)) {
    const before = saved.variants[lang];
    if (!before) continue;
    const texts = (theme: api.VariantTheme | undefined) => json([theme?.header, theme?.footer]);
    if (texts(before.theme) !== texts(after.theme)) out.push({ kind: "themeText", lang });
    if (json(before.theme?.typography) !== json(after.theme?.typography)) out.push({ kind: "themeTypography", lang });
  }
  return out;
}

/** Where the Word template of a language added to a profile with a theme comes from. */
export type TemplateChoice = { kind: "copy" } | { kind: "file"; file: string } | { kind: "none" };

/** The file name a theme file of the package shows, e.g. `logo.svg` for `theme/logo.svg`. */
export const themeFileName = (path: string | undefined) => path?.slice(path.lastIndexOf("/") + 1) ?? "";

/** The extensions of a logo picture. */
export const LOGO_EXTENSIONS = ["svg", "png", "jpg", "jpeg"];
