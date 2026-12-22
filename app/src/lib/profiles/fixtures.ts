// Synthetic fields shared by the profile tests.

import type { ProfileFamily, ProfileField, Variant } from "../api/profile";

const variant = (fields: Record<string, ProfileField> = {}): Variant => ({
  template: "templates/fr.docx",
  body: { start: "marker" },
  fields,
  options: {},
});

export const family = (
  id: string,
  name: string,
  more: Partial<ProfileFamily> = {},
  langs = ["fr"],
): ProfileFamily => ({
  id,
  name,
  default_lang: langs[0],
  variants: Object.fromEntries(langs.map((lang) => [lang, variant()])),
  ...more,
});
