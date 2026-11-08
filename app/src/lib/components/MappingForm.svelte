<!-- The mapping screen (SPEC §14): name, id, output name pattern and one row per field of a
     new or an installed profile. Nothing is saved until the profile is valid. -->
<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";

  import * as api from "$lib/api";
  import { fileName } from "$lib/convert";
  import { installOrAsk } from "$lib/dialogs";
  import { t } from "$lib/i18n/current.svelte";
  import { reloadProfiles } from "$lib/profiles.svelte";
  import { type FieldRow, TEMPLATE_EXTENSIONS, isChoice, newRow, toProfile, toRows } from "$lib/profiles";
  import WarningList from "./WarningList.svelte";

  interface Props {
    /** The profile to edit: the inspection proposal of a new profile, or an installed one. */
    profile: api.Profile;
    /** The template file a new profile is installed with; `null` for an installed profile. */
    file: string | null;
    /** The inspection warnings of the template. */
    warnings: api.Warning[];
    /** The profile was saved, with the warnings of installing a new one, or the user cancelled (`null`). */
    ondone: (saved: api.Output<api.Profile> | null) => void;
  }

  let { profile, file, warnings: inspected, ondone }: Props = $props();

  // The form starts from the profile it is given; the parent draws a new form for another one.
  const start = untrack(() => profile);
  let id = $state(start.id);
  let name = $state(start.name);
  let outputName = $state(start.output_name ?? "");
  let rows = $state<FieldRow[]>(toRows(start));
  let template = $state(start.template);
  let warnings = $state(untrack(() => inspected));
  let error = $state<string | null>(null);
  let note = $state<string | null>(null);
  let busy = $state(false);

  const installed = untrack(() => file === null);
  /** What the user typed, to tell whether there is anything to lose. */
  const snapshot = () => JSON.stringify([id, name, outputName, rows.map((row) => ({ ...row, base: undefined }))]);
  const initial = snapshot();
  const dirty = $derived(snapshot() !== initial);

  function describe(failure: unknown): string {
    return t("error.prefix", { message: api.commandError(failure).message });
  }

  /** Runs an action that can fail, showing its error and keeping the form. */
  async function attempt(action: () => Promise<void>) {
    error = null;
    note = null;
    busy = true;
    try {
      await action();
    } catch (e) {
      error = describe(e);
    } finally {
      busy = false;
    }
  }

  function save() {
    return attempt(async () => {
      const edited = toProfile(start, { id, name, outputName, rows });
      if ("key" in edited) {
        error = t(edited.key, edited.params);
        return;
      }
      const saved = installed
        ? { value: await api.updateProfile(edited.profile), warnings: [] }
        : await installOrAsk((force) => api.saveNewProfile(edited.profile, file!, force));
      if (!saved) return;
      await reloadProfiles();
      ondone(saved);
    });
  }

  function replaceTemplate() {
    return attempt(async () => {
      const picked = await open({
        multiple: false,
        directory: false,
        filters: [{ name: t("template.filter"), extensions: TEMPLATE_EXTENSIONS }],
      });
      if (!picked) return;
      const replaced = await api.replaceTemplate(id, picked);
      template = replaced.value.template;
      warnings = replaced.warnings;
      note = t("mapping.templateReplaced", { name: fileName(picked) });
      await reloadProfiles();
    });
  }
</script>

<section aria-labelledby="mapping-heading">
  <h2 id="mapping-heading">{t(installed ? "mapping.headingEdit" : "mapping.headingNew")}</h2>

  <div class="grid">
    <label for="mapping-name">{t("mapping.name")}</label>
    <input id="mapping-name" type="text" bind:value={name} />

    <label for="mapping-id">{t("mapping.id")}</label>
    <div>
      <input id="mapping-id" type="text" bind:value={id} readonly={installed} />
      {#if installed}<p class="help">{t("mapping.idFixed")}</p>{/if}
    </div>

    <label for="mapping-output">{t("mapping.outputName")}</label>
    <div>
      <input id="mapping-output" type="text" bind:value={outputName} />
      <p class="help">{t("mapping.outputNameHelp")}</p>
    </div>
  </div>

  <p class="template">
    {t("mapping.template", { name: installed ? template : fileName(file ?? "") })}
    {#if installed}
      <button type="button" disabled={busy || dirty} onclick={replaceTemplate}>
        {t("mapping.replaceTemplate")}
      </button>
      {#if dirty}<span class="help">{t("mapping.replaceBlocked")}</span>{/if}
    {/if}
  </p>
  {#if note}<p class="note" role="status">{note}</p>{/if}
  <WarningList {warnings} />
</section>

<section aria-labelledby="fields-heading">
  <h2 id="fields-heading">{t("mapping.fields")}</h2>
  {#if rows.length === 0}
    <p class="help">{t("mapping.noFields")}</p>
  {/if}
  {#each rows as row, index (index)}
    <div class="field">
      <div class="grid compact">
        <label for="key-{index}">{t("mapping.key")}</label>
        <input id="key-{index}" type="text" bind:value={row.key} />

        <label for="target-{index}">{t("mapping.target")}</label>
        <input
          id="target-{index}"
          type="text"
          placeholder={t("mapping.targetHelp")}
          bind:value={row.target}
        />

        <label for="state-{index}">{t("mapping.state")}</label>
        <select id="state-{index}" bind:value={row.state}>
          <option value="required">{t("mapping.required")}</option>
          <option value="optional">{t("mapping.optional")}</option>
          <option value="disabled">{t("mapping.disabled")}</option>
        </select>

        <label for="format-{index}">{t("mapping.format")}</label>
        <input id="format-{index}" type="text" bind:value={row.format} />

        <label for="default-{index}">{t("mapping.default")}</label>
        <input id="default-{index}" type="text" bind:value={row.default} />

        {#if isChoice(row.target)}
          <label for="options-{index}">{t("mapping.options")}</label>
          <div>
            <textarea id="options-{index}" rows="3" bind:value={row.options}></textarea>
            <p class="help">{t("mapping.optionsHelp")}</p>
          </div>
        {/if}
      </div>
      <button
        type="button"
        class="delete"
        aria-label={t("mapping.deleteField", { key: row.key })}
        onclick={() => rows.splice(index, 1)}
      >
        {t("mapping.deleteButton")}
      </button>
    </div>
  {/each}
  <button type="button" onclick={() => rows.push(newRow())}>{t("mapping.addField")}</button>
</section>

{#if error}
  <p class="error" role="alert">{error}</p>
{/if}
<div class="actions">
  <button type="button" disabled={busy} onclick={() => ondone(null)}>{t("mapping.cancel")}</button>
  <button type="button" class="primary" disabled={busy} onclick={save}>{t("mapping.save")}</button>
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: 10rem 1fr;
    gap: 0.5rem 0.75rem;
    align-items: start;
  }

  .grid.compact {
    flex: 1;
  }

  .grid label {
    padding-top: 0.4rem;
  }

  input[type="text"],
  select,
  textarea {
    width: 100%;
    box-sizing: border-box;
  }

  textarea {
    padding: 0.35rem 0.5rem;
    border: 1px solid var(--border);
    border-radius: 6px;
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }

  .help,
  .note {
    margin: 0.25rem 0 0;
    color: var(--muted);
    font-size: 0.9rem;
  }

  .template {
    margin: 1rem 0 0;
    overflow-wrap: anywhere;
  }

  .field {
    display: flex;
    gap: 0.75rem;
    align-items: flex-start;
    margin-bottom: 0.75rem;
    padding-bottom: 0.75rem;
    border-bottom: 1px solid var(--border);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.75rem;
    margin: 1.25rem 0;
  }
</style>
