<!-- The Settings screen (SPEC §14): default profile, PDF engine, output folder, UI language.
     Each change is saved at once. -->
<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";

  import * as api from "$lib/api";
  import { ENGINE_NAMES } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";
  import { profileList } from "$lib/profiles.svelte";
  import { appSettings, changeSettings, loadSettings } from "$lib/settings.svelte";

  interface Props {
    /** The screen is the one shown: the settings and the engines are read again on each opening. */
    active: boolean;
  }

  let { active }: Props = $props();

  /** The engines found on this computer; `null` while looking. */
  let engines = $state<api.PdfEngine[] | null>(null);
  let error = $state<string | null>(null);
  /** Changes when a save fails, so the controls are drawn again from the settings in effect. */
  let revision = $state(0);

  const settings = $derived(appSettings.settings);
  // `default` is what "Built-in default" stands for.
  const profiles = $derived(profileList.profiles.filter((profile) => profile.id !== "default"));
  const ENGINES: api.PdfEngine[] = ["word", "libreoffice"];

  $effect(() => {
    if (active) untrack(refresh);
  });

  async function refresh() {
    engines = null;
    error = null;
    await loadSettings().catch(show);
    engines = await api.pdfEngines().catch(() => []);
  }

  function show(failure: unknown) {
    error = t("error.prefix", { message: api.commandError(failure).message });
  }

  /**
   * Saves a change. On failure the error is shown, and the controls go back to the settings
   * in effect, which the failed change left untouched.
   */
  async function change(update: Partial<api.Settings>) {
    error = null;
    try {
      await changeSettings(update);
    } catch (failure) {
      show(failure);
      revision += 1;
    }
  }

  async function pickFolder() {
    const folder = await open({
      directory: true,
      multiple: false,
      defaultPath: settings.output_folder ?? undefined,
    });
    if (folder) await change({ output_folder: folder });
  }
</script>

{#if appSettings.unreadable}
  <p class="error" role="status">{t("settings.unreadable", { path: appSettings.file })}</p>
{/if}

{#key revision}
  <section aria-labelledby="default-profile-heading">
    <h2 id="default-profile-heading">{t("settings.profileHeading")}</h2>
    <div class="row">
      <label for="default-profile">{t("settings.profileLabel")}</label>
      <select
        id="default-profile"
        value={settings.default_profile ?? ""}
        onchange={(event) => change({ default_profile: event.currentTarget.value || null })}
      >
        <option value="">{t("settings.builtInDefault")}</option>
        {#each profiles as profile (profile.id)}
          <option value={profile.id}>{profile.name} ({profile.id})</option>
        {/each}
      </select>
    </div>
    {#if appSettings.missing_profile}
      <p class="note" role="status">
        {t("settings.profileGone", { id: appSettings.missing_profile })}
      </p>
    {/if}
    <p class="note">{t("settings.profileHelp")}</p>
  </section>

  <section aria-labelledby="pdf-engine-heading">
    <h2 id="pdf-engine-heading">{t("settings.engineHeading")}</h2>
    <fieldset>
      <legend class="note">{t("settings.engineHelp")}</legend>
      <label class="check">
        <input
          type="radio"
          name="pdf-engine"
          checked={settings.pdf_engine === null}
          onchange={() => change({ pdf_engine: null })}
        />
        {t("settings.engineAuto")}
      </label>
      {#each ENGINES as engine (engine)}
        {@const found = engines?.includes(engine) ?? false}
        <label class="check">
          <input
            type="radio"
            name="pdf-engine"
            checked={settings.pdf_engine === engine}
            disabled={!found}
            onchange={() => change({ pdf_engine: engine })}
          />
          {ENGINE_NAMES[engine]}
          <span class="state">
            {engines === null
              ? t("settings.engineLooking")
              : t(found ? "settings.engineFound" : "settings.engineMissing")}
          </span>
        </label>
      {/each}
    </fieldset>
  </section>

  <section aria-labelledby="output-folder-heading">
    <h2 id="output-folder-heading">{t("settings.folderHeading")}</h2>
    <p class="path" id="output-folder">
      {settings.output_folder
        ? t("settings.folderChosen", { folder: settings.output_folder })
        : t("settings.folderNextToInput")}
    </p>
    <div class="row">
      <button type="button" onclick={pickFolder} aria-describedby="output-folder">
        {t("settings.folderChoose")}
      </button>
      {#if settings.output_folder}
        <button type="button" onclick={() => change({ output_folder: null })}>
          {t("settings.folderReset")}
        </button>
      {/if}
    </div>
  </section>

  <section aria-labelledby="language-heading">
    <h2 id="language-heading">{t("settings.languageHeading")}</h2>
    <div class="row">
      <label for="language">{t("settings.languageLabel")}</label>
      <select
        id="language"
        value={settings.language ?? ""}
        onchange={(event) =>
          change({ language: (event.currentTarget.value || null) as api.Settings["language"] })}
      >
        <option value="">{t("settings.languageSystem")}</option>
        <!-- Each language is named in itself. -->
        <option value="en">English</option>
        <option value="fr">Français</option>
      </select>
    </div>
  </section>

{/key}

<div aria-live="polite">
  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
</div>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 0.75rem;
  }

  select {
    flex: 1;
    min-width: 12rem;
  }

  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    margin-bottom: 0.5rem;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-top: 0.4rem;
  }

  input[type="radio"] {
    margin: 0;
    accent-color: var(--accent);
  }

  .state,
  .note,
  .path {
    color: var(--muted);
  }

  .state {
    font-size: 0.9rem;
  }

  .note {
    margin: 0.5rem 0 0;
    font-size: 0.9rem;
  }

  .path {
    margin: 0 0 0.5rem;
    overflow-wrap: anywhere;
  }
</style>
