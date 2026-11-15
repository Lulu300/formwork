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
  import {
    type FieldRow,
    type FieldState,
    TEMPLATE_EXTENSIONS,
    isChoice,
    newRow,
    parseOptions,
    toProfile,
    toRows,
  } from "$lib/profiles";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Select from "$lib/ui/Select.svelte";
  import TagInput from "$lib/ui/TagInput.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";
  import WarningList from "./WarningList.svelte";

  const STATES: FieldState[] = ["required", "optional", "disabled"];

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
      showToast({ message: t("mapping.templateReplaced", { name: fileName(picked) }) });
      await reloadProfiles();
    });
  }
</script>

<div class="screen mapping">
  <Card title={t(installed ? "mapping.headingEdit" : "mapping.headingNew")}>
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
        <input id="mapping-output" class="mono" type="text" bind:value={outputName} />
        <p class="help">{t("mapping.outputNameHelp")}</p>
      </div>
    </div>

    <div class="template">
      <p>{t("mapping.template", { name: installed ? template : fileName(file ?? "") })}</p>
      {#if installed}
        <Button size="small" disabled={busy || dirty} onclick={replaceTemplate}>
          {t("mapping.replaceTemplate")}
        </Button>
        {#if dirty}<span class="help">{t("mapping.replaceBlocked")}</span>{/if}
      {/if}
    </div>
    <WarningList {warnings} />
  </Card>

  <Card title={t("mapping.fields")}>
    {#if rows.length === 0}
      <p class="help">{t("mapping.noFields")}</p>
    {/if}
    {#each rows as row, index (index)}
      <div class="field">
        <div class="grid">
          <label for="key-{index}">{t("mapping.key")}</label>
          <input id="key-{index}" class="mono" type="text" bind:value={row.key} />

          <label for="target-{index}">{t("mapping.target")}</label>
          <input
            id="target-{index}"
            class="mono"
            type="text"
            placeholder={t("mapping.targetHelp")}
            bind:value={row.target}
          />

          <label for="state-{index}">{t("mapping.state")}</label>
          <Select
            id="state-{index}"
            options={STATES.map((state) => ({ value: state, label: t(`mapping.${state}`) }))}
            value={row.state}
            onchange={(state) => (row.state = state as FieldState)}
          />

          <label for="format-{index}">{t("mapping.format")}</label>
          <input id="format-{index}" type="text" bind:value={row.format} />

          <label for="default-{index}">{t("mapping.default")}</label>
          <input id="default-{index}" type="text" bind:value={row.default} />

          {#if isChoice(row.target)}
            <label for="options-{index}">{t("mapping.options")}</label>
            <div>
              <TagInput
                id="options-{index}"
                values={parseOptions(row.options)}
                onchange={(values) => (row.options = values.join("\n"))}
              />
            </div>
          {/if}
        </div>
        <Button
          size="small"
          variant="destructive"
          aria-label={t("mapping.deleteField", { key: row.key })}
          onclick={() => rows.splice(index, 1)}
        >
          {t("mapping.deleteButton")}
        </Button>
      </div>
    {/each}
    <Button onclick={() => rows.push(newRow())}>
      <Icon name="plus" size={14} />
      {t("mapping.addField")}
    </Button>
  </Card>

  {#if error}
    <Banner tone="error">{error}</Banner>
  {/if}
  <div class="actions">
    <Button disabled={busy} onclick={() => ondone(null)}>{t("mapping.cancel")}</Button>
    <Button variant="primary" disabled={busy} onclick={save}>{t("mapping.save")}</Button>
  </div>
</div>

<style>
  .mapping {
    max-width: 960px;
    width: 100%;
    margin-inline: auto;
  }

  .grid {
    display: grid;
    flex: 1;
    grid-template-columns: 10rem minmax(0, 1fr);
    align-items: start;
    gap: 8px 12px;
    min-width: 0;
  }

  .grid > label {
    padding-top: 8px;
    color: var(--head);
    font-size: 13px;
    font-weight: 600;
  }

  .help {
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 12px;
  }

  .template {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    margin-top: 16px;
    padding-top: 12px;
    border-top: 1px solid var(--rule);
    overflow-wrap: anywhere;
  }

  .template p {
    margin: 0;
  }

  .field {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    margin-bottom: 12px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--rule);
  }

  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
