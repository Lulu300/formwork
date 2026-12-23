// "Inspect a Word template" (SPEC §14): what Formwork finds in a template file, read-only,
// before any profile exists, and the way from there into the creation flow with the same file.

import { open } from "@tauri-apps/plugin-dialog";

import type { Profile, StyleRole, Variant } from "#lib/api/profile.ts";
import type { Warning } from "#lib/api/results.ts";
import type { ProfilePlace } from "#lib/api/templates.ts";
import * as templatesApi from "#lib/api/templates.ts";
import { t } from "#lib/i18n/current.svelte.ts";
import { TEMPLATE_EXTENSIONS } from "#lib/profiles/files.ts";

/** What inspecting a template file found: the profile `inspect` proposes, and its places. */
export interface Inspection {
  file: string;
  /** The language a variant made from the file gets, e.g. `fr`; `und` when it states none. */
  lang: string;
  /** The proposed variant: fields, styles, body start. Nothing of it is saved. */
  variant: Profile;
  /** Every place of the template a field could write to, with the proposed fields that use it. */
  places: ProfilePlace[];
  warnings: Warning[];
}

/** Asks for a Word template file; `null` when the user cancels. */
export async function pickTemplate(): Promise<string | null> {
  return open({
    multiple: false,
    directory: false,
    filters: [{ name: t("template.filter"), extensions: TEMPLATE_EXTENSIONS }],
  });
}

/** Reads `file` with the engine's inspection and writes nothing. A failure rejects with the command error. */
export async function inspectFile(file: string): Promise<Inspection> {
  const [inspected, lang] = await Promise.all([templatesApi.inspectTemplate(file), templatesApi.templateLanguage(file)]);
  const places = await templatesApi.templatePlaces(file, inspected.value.fields);
  return { file, lang, variant: inspected.value, places, warnings: inspected.warnings };
}

/** The template a new profile starts from, handed over by the inspection until the editor takes it. */
let handedOver: string | null = null;

/** Hands `file` to the creation flow: the next new-profile editor starts from it (`takeStartFile`). */
export function startFrom(file: string): void {
  handedOver = file;
}

/** The file handed over by `startFrom`, once: the editor of a new profile starts from it. */
export function takeStartFile(): string | null {
  const file = handedOver;
  handedOver = null;
  return file;
}

/** The style roles a template's inspection names, in role order, each with the style it maps to. */
export function namedStyles(variant: Pick<Variant, "styles">): [StyleRole, string][] {
  return Object.entries(variant.styles ?? {}) as [StyleRole, string][];
}

/**
 * Starts the editor of a new profile from the file `startFrom` handed over, if any. An
 * editor of an installed profile leaves it alone, but the hand-over is spent either way.
 */
export async function startFromHandedOver(editor: { isNew: boolean; chooseTemplate(file: string): Promise<void> }): Promise<void> {
  const file = takeStartFile();
  if (file && editor.isNew) await editor.chooseTemplate(file);
}
