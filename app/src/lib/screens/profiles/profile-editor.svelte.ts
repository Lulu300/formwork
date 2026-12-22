// The state of the profile editor (05-01 to 05-08): the profile being edited, its field
// rows per language, and the actions that change it.
//
// Name, organization, kind, output name, default language, fields, typography, layout, a
// bake of the layout rules into a template (L5) and the look of the theme part are a draft
// until "Save". Adding or removing a language, replacing a template, adding or removing
// the theme part and its files change the installed profile at once, since a new template
// needs its preview made (D11); the draft then takes the new state of the variants and
// keeps its other edits. A new profile starts from a Word template, the blank one or a
// built-in theme (V4-D12).

import type { ProfileFamily } from "$lib/api/profile";
import type { Warning } from "$lib/api/results";
import * as profilesApi from "$lib/api/profiles";
import * as resultsApi from "$lib/api/results";
import * as templatesApi from "$lib/api/templates";
import { confirm } from "$lib/ui/alerts.svelte";
import type { MessageKey } from "$lib/i18n";
import { remarkedLanguages } from "$lib/profiles/changes";
import { toFields } from "$lib/profiles/rows";
import { profileSaved, reloadProfiles, renderInBackground, renderMissingPreviews } from "$lib/profiles.svelte";
import { t } from "$lib/i18n/current.svelte";
import { clone } from "./editor-draft.svelte";
import { TemplateEditor } from "./editor-templates.svelte";

/** Why saving did not happen: a command error, or rows that cannot become fields. */
export type SaveFailure = { message: string } | { key: MessageKey; params: Record<string, string> };

/** The profile editor of an installed profile (`id`) or of a new one (`null`). */
export class ProfileEditor extends TemplateEditor {
  /**
   * The languages whose template the last save marked again (TPL-29): their previews went
   * out of date though their pages look the same, which the preview column says.
   */
  remarked = $state<string[]>([]);

  /** What happened to the profile outside the app since it was read: changed, or removed. */
  elsewhere = $state<"changed" | "removed" | null>(null);

  /** The profile as changed elsewhere, which "Reload" takes. */
  private newer: ProfileFamily | null = null;

  /**
   * Follows a change of the installed profile made outside the app: `stored` is the profile
   * as listed now, `undefined` when it was removed. Without unsaved changes the editor
   * reloads in place; with them it keeps them and tells (`elsewhere`) until `reload`.
   * Returns whether the editor can go: the profile is removed and nothing is unsaved.
   */
  outside(stored: ProfileFamily | undefined): boolean {
    if (this.isNew || this.missing) return false;
    if (!stored) {
      this.elsewhere = "removed";
      return !this.dirty;
    }
    if (stored.modified === this.saved.modified && this.elsewhere !== "removed") return false;
    this.newer = clone(stored);
    if (this.dirty) this.elsewhere = "changed";
    else this.reload();
    return false;
  }

  /** Takes the profile as changed elsewhere, dropping the unsaved changes. */
  reload(): void {
    if (this.newer) this.load(this.newer);
    this.newer = null;
    this.elsewhere = null;
  }

  /**
   * Whether saving would replace a newer profile, which the user then confirms; read from
   * the installed profiles, not from the list, which may not have caught up.
   */
  private async replacesNewer(): Promise<boolean> {
    if (this.isNew || this.elsewhere === "removed") return false;
    const listed = await profilesApi.listProfiles().catch(() => undefined);
    const stored = listed?.value.find((profile) => profile.id === this.id);
    return stored !== undefined && stored.modified !== this.saved.modified;
  }

  // Saving

  /**
   * Saves the profile. A new profile asks before replacing an installed one with the same
   * id. Returns the saved profile, `null` when the user declined, or what went wrong.
   */
  async save(): Promise<{ saved: ProfileFamily } | null | SaveFailure> {
    const edited = this.edited;
    for (const [lang, rows] of Object.entries(this.rows)) {
      const fields = toFields(rows, this.wordLanguages.includes(lang));
      if ("key" in fields) return fields;
    }
    const remarked = this.isNew ? [] : remarkedLanguages(this.saved, edited);
    try {
      if (await this.replacesNewer()) {
        const replace = await confirm({
          title: t("editor.overwriteTitle"),
          message: t("editor.overwriteQuestion"),
          confirmLabel: t("overwrite.confirm"),
        });
        if (!replace) return null;
      }
      const baked = await this.makeBakes();
      const saved = this.isNew ? await this.install(edited) : await profilesApi.saveProfile(edited);
      if (!saved) return null;
      this.warnings = [...baked.warnings, ...saved.warnings];
      this.remarked = remarked;
      profileSaved(saved.value.id);
      await reloadProfiles();
      if (this.isNew && this.start === "word") await renderMissingPreviews(saved.value.id);
      // A baked template needs its preview made again (D11).
      for (const lang of baked.langs) renderInBackground(saved.value.id, lang);
      this.load(saved.value);
      this.elsewhere = null;
      this.newer = null;
      // A fix may have solved a problem of the pending check.
      await this.recheck().catch(() => undefined);
      return { saved: saved.value };
    } catch (e) {
      return { message: resultsApi.commandError(e).message };
    }
  }

  /**
   * Makes the bakes confirmed in the Layout tab, before the profile is saved over them. A
   * bake made leaves the draft, so that a failed save does not make it twice. Returns
   * their warnings and languages.
   */
  private async makeBakes(): Promise<{ warnings: Warning[]; langs: string[] }> {
    const made = { warnings: [] as Warning[], langs: [] as string[] };
    if (this.id === null) return made;
    for (const [lang, request] of Object.entries(this.bakes)) {
      const baked = await templatesApi.bakeTemplate(this.id, lang, request, { install: true });
      made.warnings.push(...baked.warnings);
      made.langs.push(lang);
      const { [lang]: _done, ...rest } = this.bakes;
      this.bakes = rest;
    }
    return made;
  }
}
