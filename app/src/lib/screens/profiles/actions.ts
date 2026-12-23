// Profile actions shared by the list, the preview window, the editor and the Convert
// screen: export to a file, start a Markdown document, tell profile files apart and check
// a variant's template.

import { save } from "@tauri-apps/plugin-dialog";

import type { ProfileFamily } from "#lib/api/profile.ts";
import * as convertApi from "#lib/api/convert.ts";
import * as documentsApi from "#lib/api/documents.ts";
import * as profilesApi from "#lib/api/profiles.ts";
import * as resultsApi from "#lib/api/results.ts";
import * as templatesApi from "#lib/api/templates.ts";
import { fileName } from "#lib/convert.ts";
import { fieldLabel, t } from "#lib/i18n/current.svelte.ts";
import { PROFILE_EXTENSIONS } from "#lib/profiles/files.ts";
import { noteWarnings, reloadProfiles } from "#lib/profiles.svelte.ts";
import { showToast } from "#lib/ui/toasts.svelte.ts";
import type { ProfileEditor } from "./profile-editor.svelte";
import { pendingCheck } from "./replace";
import { revealLabel } from "#lib/work.svelte.ts";

/** Deletes the installed profile, refreshes the list and says so. A failure rejects with the command error. */
export async function deleteProfile(profile: ProfileFamily): Promise<void> {
  await profilesApi.removeProfile(profile.id);
  await reloadProfiles();
  showToast({ message: t("delete.done", { name: profile.name }) });
}

/**
 * Asks where to write the profile and exports it. The save dialog already asks before
 * replacing an existing file, so the export replaces it without asking again. A message
 * says where it went; its warnings join the list notes. A failure rejects with the
 * command error.
 */
export async function exportProfileFile(profile: ProfileFamily): Promise<void> {
  const out = await save({
    defaultPath: `${profile.id}.formwork-profile`,
    filters: [{ name: t("profile.exportFilter"), extensions: ["formwork-profile"] }],
  });
  if (!out) return;
  const written = await profilesApi.exportProfile(profile.id, out);
  noteWarnings(written.warnings);
  showToast({ message: t("profiles.exported", { name: profile.name }) });
}

/**
 * Asks where to save a Markdown starter for the profile `id` in the language `lang` and
 * writes it (SPEC §6.2). The save dialog opens in `folder` when given, e.g. the folder of
 * the open file, and already asks before replacing a file. A message names the file, with
 * its warnings, and offers to show it in its folder. A failure rejects with the command
 * error.
 */
export async function newMarkdownDocument(id: string, lang: string, folder?: string): Promise<void> {
  const name = `${id}-${lang}.md`;
  const out = await save({
    defaultPath: folder ? `${folder}${folder.includes("\\") ? "\\" : "/"}${name}` : name,
    filters: [{ name: t("starter.filter"), extensions: ["md"] }],
  });
  if (!out) return;
  const { value: path, warnings } = await documentsApi.newDocument(id, lang, out);
  const reveal = () =>
    convertApi.revealPath(path).catch((e) => showToast({ tone: "error", message: resultsApi.commandError(e).message }));
  showToast({
    message: t("starter.written", { name: fileName(path) }),
    detail: warnings.map((warning) => `${warning.id}: ${warning.message}`).join("\n") || undefined,
    actions: [{ label: revealLabel(), run: () => void reveal() }],
  });
}

/** Whether a dropped file is a profile file to import. */
export function isProfileFile(path: string): boolean {
  return PROFILE_EXTENSIONS.some((extension) => path.toLowerCase().endsWith(`.${extension}`));
}

/**
 * Checks the stored Word template of the variant `lang` of the open profile, at any
 * time, and shows the result in the editor's check panel (TPL-23). Accept and Restore
 * show only while a replaced template is pending (`check.pending`). A check of the
 * same language already shown keeps its matched fields. A failure rejects with the
 * command error.
 */
export async function checkTemplateNow(editor: ProfileEditor, lang: string): Promise<void> {
  if (editor.id === null) return;
  const check = await templatesApi.checkTemplate(editor.id, lang);
  const shown = editor.checked;
  if (shown?.lang === lang) {
    editor.checked = { ...shown, check };
    return;
  }
  const labels = Object.fromEntries(
    (editor.rows[lang] ?? []).map((row) => [row.key, row.label.trim() || fieldLabel(row.key)]),
  );
  editor.checked = pendingCheck(lang, check, labels, false);
}
