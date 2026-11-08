<!-- The Profiles screen (SPEC §14): the profiles, their actions, new profiles and the mapping
     screen. The list is the one the Convert screen picks from. -->
<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";

  import * as api from "$lib/api";
  import MappingForm from "$lib/components/MappingForm.svelte";
  import WarningList from "$lib/components/WarningList.svelte";
  import { newestOnly } from "$lib/convert";
  import { confirm, installOrAsk, writeOrAsk } from "$lib/dialogs";
  import { t } from "$lib/i18n/current.svelte";
  import { fieldCount, fileStem, TEMPLATE_EXTENSIONS, templateExtension } from "$lib/profiles";
  import { importProfileFile, profileList, reloadProfiles } from "$lib/profiles.svelte";

  /** The mapping screen, when it is open: a new profile (with its template file) or an installed one. */
  interface Mapping {
    profile: api.Profile;
    file: string | null;
    warnings: api.Warning[];
  }

  let mapping = $state<Mapping | null>(null);
  /** The "from the blank template" form, when it is open. */
  let blank = $state<{ id: string; name: string } | null>(null);
  /** The id was typed: it stops following the name. */
  let idTyped = false;
  let error = $state<string | null>(null);
  let note = $state<string | null>(null);
  /** The warnings of the last profile installed from a template. */
  let warnings = $state<api.Warning[]>([]);
  let busy = $state(false);
  const proposals = newestOnly();

  /** Runs an action that can fail, showing its error. */
  async function attempt(action: () => Promise<void>) {
    error = null;
    note = null;
    warnings = [];
    busy = true;
    try {
      await action();
    } catch (e) {
      error = t("error.prefix", { message: api.commandError(e).message });
    } finally {
      busy = false;
    }
  }

  function edit(profile: api.Profile) {
    error = note = null;
    blank = null;
    mapping = { profile: $state.snapshot(profile), file: null, warnings: [] };
  }

  /** The mapping screen closed: after a save the list says what happened. */
  function closed(saved: api.Output<api.Profile> | null) {
    const was = mapping;
    mapping = null;
    warnings = saved?.warnings ?? [];
    if (saved) {
      const key = was?.file === null ? "profiles.saved" : "profiles.created";
      note = t(key, { name: saved.value.name });
    }
  }

  function openBlank() {
    error = note = null;
    idTyped = false;
    blank = { id: "", name: "" };
  }

  async function nameTyped() {
    if (!blank || idTyped) return;
    const fresh = proposals.start();
    const id = await api.slug(blank.name);
    if (fresh() && blank && !idTyped) blank.id = id;
  }

  const createBlank = () =>
    attempt(async () => {
      if (!blank) return;
      const { id, name } = blank;
      const created = await installOrAsk((force) => api.newBlankProfile(id.trim(), name.trim(), force));
      if (!created) return;
      blank = null;
      note = t("profiles.created", { name: created.name });
      await reloadProfiles();
    });

  const newFromTemplate = () =>
    attempt(async () => {
      const file = await open({
        multiple: false,
        directory: false,
        filters: [{ name: t("template.filter"), extensions: TEMPLATE_EXTENSIONS }],
      });
      if (!file) return;
      const inspected = await api.inspectTemplate(file);
      const stem = fileStem(file);
      blank = null;
      mapping = {
        profile: { ...inspected.value, id: await api.slug(stem), name: stem },
        file,
        warnings: inspected.warnings,
      };
    });

  const importFile = () =>
    attempt(async () => {
      const imported = await importProfileFile();
      if (imported) note = t("profile.imported", { name: imported.name });
    });

  const openInWord = (profile: api.Profile) =>
    attempt(async () => {
      const extension = templateExtension(profile.template);
      const out = await save({
        defaultPath: `${profile.id}.${extension}`,
        filters: [{ name: t("template.filter"), extensions: [extension] }],
      });
      if (!out) return;
      const written = await writeOrAsk((force) => api.exportTemplate(profile.id, out, force));
      if (!written) return;
      await api.openPath(out);
      note = t("profiles.templateOpened", { path: out });
    });

  const exportFile = (profile: api.Profile) =>
    attempt(async () => {
      const out = await save({
        defaultPath: `${profile.id}.formwork-profile`,
        filters: [{ name: t("profile.exportFilter"), extensions: ["formwork-profile"] }],
      });
      if (!out) return;
      const written = await writeOrAsk((force) => api.exportProfile(profile.id, out, force));
      if (written) note = t("profiles.exported", { name: profile.name, path: out });
    });

  const remove = (profile: api.Profile) =>
    attempt(async () => {
      const question =
        profile.id === "default"
          ? t("profiles.removeDefaultQuestion", { id: profile.id })
          : t("profiles.removeQuestion", { name: profile.name, id: profile.id });
      if (!(await confirm(question, t("profiles.removeTitle"), t("profiles.removeConfirm")))) return;
      await api.removeProfile(profile.id);
      note = t("profiles.removed", { name: profile.name });
      await reloadProfiles();
    });
</script>

{#if mapping}
  {#key mapping}
    <MappingForm
      profile={mapping.profile}
      file={mapping.file}
      warnings={mapping.warnings}
      ondone={closed}
    />
  {/key}
{:else}
  <section aria-labelledby="profiles-heading">
    <h2 id="profiles-heading">{t("tabs.profiles")}</h2>
    <p class="help">{t("profiles.hint")}</p>

    {#if profileList.profiles.length === 0}
      <p class="help">{t("profiles.empty")}</p>
    {/if}
    <ul class="profiles">
      {#each profileList.profiles as profile (profile.id)}
        {@const builtIn = profile.id === "default" && profileList.builtInDefault}
        <li>
          <p class="title">
            <strong>{profile.name}</strong> <code>{profile.id}</code>
            {#if builtIn}<span class="badge">{t("profiles.builtIn")}</span>{/if}
            <span class="count">{t("profiles.fieldCount", { count: fieldCount(profile) })}</span>
          </p>
          <div class="row">
            <button type="button" disabled={busy} onclick={() => edit(profile)}>
              {t("profiles.edit")}
            </button>
            <button type="button" disabled={busy} onclick={() => openInWord(profile)}>
              {t("profiles.openInWord")}
            </button>
            <button type="button" disabled={busy} onclick={() => exportFile(profile)}>
              {t("profiles.export")}
            </button>
            {#if !builtIn}
              <button type="button" disabled={busy} onclick={() => remove(profile)}>
                {t("profiles.remove")}
              </button>
            {/if}
          </div>
        </li>
      {/each}
    </ul>
    {#each profileList.notes as profileNote, index (index)}
      <p class="help">{profileNote}</p>
    {/each}
  </section>

  <section aria-labelledby="new-heading">
    <h2 id="new-heading">{t("profiles.newHeading")}</h2>
    <div class="row">
      <button type="button" disabled={busy} onclick={openBlank}>{t("profiles.newBlank")}</button>
      <button type="button" disabled={busy} onclick={newFromTemplate}>
        {t("profiles.newFromTemplate")}
      </button>
      <button type="button" disabled={busy} onclick={importFile}>{t("profile.import")}</button>
    </div>

    {#if blank}
      <form
        class="blank"
        onsubmit={(event) => {
          event.preventDefault();
          createBlank();
        }}
      >
        <h3>{t("profiles.blankHeading")}</h3>
        <label for="blank-name">{t("mapping.name")}</label>
        <input id="blank-name" type="text" bind:value={blank.name} oninput={nameTyped} />
        <label for="blank-id">{t("mapping.id")}</label>
        <input
          id="blank-id"
          type="text"
          bind:value={blank.id}
          oninput={() => (idTyped = true)}
        />
        <div class="row">
          <button type="submit" class="primary" disabled={busy}>{t("profiles.blankCreate")}</button>
          <button type="button" disabled={busy} onclick={() => (blank = null)}>
            {t("mapping.cancel")}
          </button>
        </div>
      </form>
    {/if}
  </section>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}
  {#if note}
    <p class="help" role="status">{note}</p>
  {/if}
  <WarningList {warnings} />
{/if}

<style>
  .help {
    margin: 0 0 0.75rem;
    color: var(--muted);
    font-size: 0.9rem;
    overflow-wrap: anywhere;
  }

  .profiles {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .profiles li + li {
    margin-top: 0.75rem;
    padding-top: 0.75rem;
    border-top: 1px solid var(--border);
  }

  .title {
    margin: 0 0 0.4rem;
  }

  .badge {
    padding: 0 0.4rem;
    border-radius: 4px;
    background: var(--accent-soft);
    font-size: 0.8rem;
  }

  .count {
    margin-left: 0.5rem;
    color: var(--muted);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .blank {
    display: grid;
    grid-template-columns: 8rem 1fr;
    gap: 0.5rem 0.75rem;
    align-items: center;
    margin-top: 1rem;
  }

  .blank h3,
  .blank .row {
    grid-column: 1 / -1;
    margin: 0;
    font-size: 1rem;
  }
</style>
