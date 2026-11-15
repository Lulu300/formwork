// Profiles screen logic that does not touch the UI: field counts, the rows of the mapping
// screen and their conversion to and from profile fields, id proposal.

import type { Profile, ProfileField } from "./api";
import { fileName } from "./convert";
import type { MessageKey } from "./i18n";

/** The state of a field in the mapping screen. */
export type FieldState = "required" | "optional" | "disabled";

/** One row of the mapping screen: the text the user edits, and the field it came from. */
export interface FieldRow {
  key: string;
  target: string;
  state: FieldState;
  format: string;
  default: string;
  /** One allowed value per line, for a `choice:` target. */
  options: string;
  /** The field as loaded: the parts the row does not show (`source`) are kept from it. */
  base: ProfileField;
}

/** Why a row set cannot become profile fields: a message of the UI and its values. */
export interface RowsError {
  key: MessageKey;
  params: Record<string, string>;
}

/** The number of fields of a profile that convert: the disabled ones are not counted. */
export function fieldCount(profile: Pick<Profile, "fields">): number {
  return Object.values(profile.fields).filter((field) => !field.disabled).length;
}

/** The mapping rows of a profile, in field order. */
export function toRows(profile: Pick<Profile, "fields">): FieldRow[] {
  return Object.entries(profile.fields).map(([key, field]) => ({
    key,
    target: field.target ?? "",
    state: field.disabled ? "disabled" : field.required ? "required" : "optional",
    format: field.format ?? "",
    default: field.default ?? "",
    options: (field.options ?? []).join("\n"),
    base: field,
  }));
}

/** A row for a field the user adds: a key and a target, optional until changed. */
export function newRow(): FieldRow {
  return { key: "", target: "", state: "optional", format: "", default: "", options: "", base: {} };
}

/** Whether a target names a checkbox group, whose allowed values the row edits. */
export function isChoice(target: string): boolean {
  return target.trim().startsWith("choice:");
}

/** The allowed values typed in a row: one per line, without blank lines. */
export function parseOptions(text: string): string[] {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");
}

/** The field a row stands for. Empty texts leave the part unset; `source` and `label` are kept. */
function toField(row: FieldRow): ProfileField {
  const field: ProfileField = {};
  if (row.base.source !== undefined) field.source = row.base.source;
  if (row.base.label !== undefined) field.label = row.base.label;
  if (row.target.trim()) field.target = row.target.trim();
  if (row.state === "required") field.required = true;
  if (row.state === "disabled") field.disabled = true;
  if (row.format.trim()) field.format = row.format.trim();
  if (row.default.trim()) field.default = row.default.trim();
  const allowed = isChoice(row.target) ? parseOptions(row.options) : (row.base.options ?? []);
  if (allowed.length > 0) field.options = allowed;
  return field;
}

/**
 * The profile fields of the rows, in row order. A key must be filled in and unique: the
 * engine reads fields by key, and an object cannot hold two. The engine checks the targets.
 */
export function toFields(rows: FieldRow[]): { fields: Record<string, ProfileField> } | RowsError {
  const fields: Record<string, ProfileField> = {};
  for (const row of rows) {
    const key = row.key.trim();
    if (key === "") return { key: "mapping.errorEmptyKey", params: {} };
    if (Object.hasOwn(fields, key)) return { key: "mapping.errorDuplicateKey", params: { key } };
    fields[key] = toField(row);
  }
  return { fields };
}

/** What the mapping screen edits. */
export interface MappingEdit {
  id: string;
  name: string;
  outputName: string;
  rows: FieldRow[];
}

/** `base` with the edited id, name, output name pattern and fields; everything else stays. */
export function toProfile(base: Profile, edit: MappingEdit): { profile: Profile } | RowsError {
  const fields = toFields(edit.rows);
  if ("key" in fields) return fields;
  const profile: Profile = { ...base, id: edit.id.trim(), name: edit.name.trim(), fields: fields.fields };
  if (edit.outputName.trim()) profile.output_name = edit.outputName.trim();
  else delete profile.output_name;
  return { profile };
}

/** The file name without its extension: the text a profile id and name are proposed from. */
export function fileStem(path: string): string {
  const name = fileName(path);
  const dot = name.lastIndexOf(".");
  return dot > 0 ? name.slice(0, dot) : name;
}

/** The extensions of the files that can be a template. */
export const TEMPLATE_EXTENSIONS = ["docx", "dotx"];

/** The extension of a profile template (`docx` or `dotx`), as the dialogs offer it. */
export function templateExtension(template: string): "docx" | "dotx" {
  return template.toLowerCase().endsWith(".dotx") ? "dotx" : "docx";
}
