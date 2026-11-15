<!-- The Profiles screen (SPEC §14): the profiles, their actions, new profiles and the mapping
     screen. The list is the one the Convert screen picks from. The mapping screen is a
     view of the Profiles tab (nav.svelte.ts). -->
<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";

  import * as api from "$lib/api";
  import MappingForm from "$lib/components/MappingForm.svelte";
  import WarningList from "$lib/components/WarningList.svelte";
  import { newestOnly } from "$lib/convert";
  import { installOrAsk, writeOrAsk } from "$lib/dialogs";
  import { t } from "$lib/i18n/current.svelte";
  import { nav } from "$lib/nav.svelte";
  import { fieldCount, fileStem, TEMPLATE_EXTENSIONS, templateExtension } from "$lib/profiles";
  import { importProfileFile, profileList, reloadProfiles } from "$lib/profiles.svelte";
  import { confirm } from "$lib/ui/alerts.svelte";
  import Badge from "$lib/ui/Badge.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";

  const view = $derived(nav.view("profiles"));
  /** The "from the blank template" window is open. */
  let blankOpen = $state(false);
  let blank = $state({ id: "", name: "" });
  /** The id was typed: it stops following the name. */
  let idTyped = false;
  let error = $state<string | null>(null);
  /** The warnings of the last profile installed from a template. */
  let warnings = $state<api.Warning[]>([]);
  let busy = $state(false);
  const proposals = newestOnly();

  /** Runs an action that can fail, showing its error. */
  async function attempt(action: () => Promise<void>) {
    error = null;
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
    error = null;
    void nav.push(
      { name: "mapping", profile: $state.snapshot(profile), file: null, warnings: [] },
      "profiles",
    );
  }

  /** The mapping screen closed: after a save a message says what happened. */
  async function closed(saved: api.Output<api.Profile> | null) {
    const was = nav.view("profiles");
    await nav.back("profiles");
    warnings = saved?.warnings ?? [];
    if (saved) {
      const key = was.name === "mapping" && was.file === null ? "profiles.saved" : "profiles.created";
      showToast({ message: t(key, { name: saved.value.name }) });
    }
  }

  function openBlank() {
    error = null;
    idTyped = false;
    blank = { id: "", name: "" };
    blankOpen = true;
  }

  async function nameTyped() {
    if (idTyped) return;
    const fresh = proposals.start();
    const id = await api.slug(blank.name);
    if (fresh() && blankOpen && !idTyped) blank.id = id;
  }

  const createBlank = () =>
    attempt(async () => {
      const { id, name } = blank;
      const created = await installOrAsk((force) => api.newBlankProfile(id.trim(), name.trim(), force));
      if (!created) return;
      blankOpen = false;
      showToast({ message: t("profiles.created", { name: created.name }) });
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
      await nav.push(
        {
          name: "mapping",
          profile: { ...inspected.value, id: await api.slug(stem), name: stem },
          file,
          warnings: inspected.warnings,
        },
        "profiles",
      );
    });

  const importFile = () =>
    attempt(async () => {
      const imported = await importProfileFile();
      if (imported) showToast({ message: t("profile.imported", { name: imported.name }) });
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
      showToast({ message: t("profiles.templateOpened", { path: out }) });
    });

  const exportFile = (profile: api.Profile) =>
    attempt(async () => {
      const out = await save({
        defaultPath: `${profile.id}.formwork-profile`,
        filters: [{ name: t("profile.exportFilter"), extensions: ["formwork-profile"] }],
      });
      if (!out) return;
      const written = await writeOrAsk((force) => api.exportProfile(profile.id, out, force));
      if (written) showToast({ message: t("profiles.exported", { name: profile.name, path: out }) });
    });

  const remove = (profile: api.Profile) =>
    attempt(async () => {
      const message =
        profile.id === "default"
          ? t("profiles.removeDefaultQuestion", { id: profile.id })
          : t("profiles.removeQuestion", { name: profile.name, id: profile.id });
      const removing = await confirm({
        title: t("profiles.removeTitle"),
        message,
        confirmLabel: t("profiles.removeConfirm"),
      });
      if (!removing) return;
      await api.removeProfile(profile.id);
      showToast({ message: t("profiles.removed", { name: profile.name }) });
      await reloadProfiles();
    });
</script>

{#if view.name === "mapping"}
  {#key view}
    <MappingForm profile={view.profile} file={view.file} warnings={view.warnings} ondone={closed} />
  {/key}
{:else}
  <div class="screen profiles">
    <Card title={t("tabs.profiles")}>
      <p class="help">{t("profiles.hint")}</p>

      {#if profileList.profiles.length === 0}
        <p class="help">{t("profiles.empty")}</p>
      {/if}
      <ul class="list">
        {#each profileList.profiles as profile (profile.id)}
          {@const builtIn = profile.id === "default" && profileList.builtInDefault}
          <li>
            <div class="title">
              <strong>{profile.name}</strong>
              <code>{profile.id}</code>
              {#if builtIn}<Badge tone="jade">{t("profiles.builtIn")}</Badge>{/if}
              <span class="count">{t("profiles.fieldCount", { count: fieldCount(profile) })}</span>
            </div>
            <div class="row">
              <Button size="small" disabled={busy} onclick={() => edit(profile)}>
                {t("profiles.edit")}
              </Button>
              <Button size="small" disabled={busy} onclick={() => openInWord(profile)}>
                {t("profiles.openInWord")}
              </Button>
              <Button size="small" disabled={busy} onclick={() => exportFile(profile)}>
                {t("profiles.export")}
              </Button>
              {#if !builtIn}
                <Button size="small" variant="destructive" disabled={busy} onclick={() => remove(profile)}>
                  {t("profiles.remove")}
                </Button>
              {/if}
            </div>
          </li>
        {/each}
      </ul>
      {#each profileList.notes as profileNote, index (index)}
        <p class="help">{profileNote}</p>
      {/each}
    </Card>

    <Card title={t("profiles.newHeading")}>
      <div class="row">
        <Button variant="primary" disabled={busy} onclick={openBlank}>{t("profiles.newBlank")}</Button>
        <Button disabled={busy} onclick={newFromTemplate}>{t("profiles.newFromTemplate")}</Button>
        <Button disabled={busy} onclick={importFile}>{t("profile.import")}</Button>
      </div>
    </Card>

    {#if error && !blankOpen}
      <Banner tone="error">{error}</Banner>
    {/if}
    <WarningList {warnings} />
  </div>
{/if}

<Modal bind:open={blankOpen} title={t("profiles.blankHeading")}>
  <form
    id="blank-form"
    class="blank"
    onsubmit={(event) => {
      event.preventDefault();
      createBlank();
    }}
  >
    <label for="blank-name">{t("mapping.name")}</label>
    <input id="blank-name" type="text" bind:value={blank.name} oninput={nameTyped} />
    <label for="blank-id">{t("mapping.id")}</label>
    <input id="blank-id" type="text" bind:value={blank.id} oninput={() => (idTyped = true)} />
  </form>
  {#if error && blankOpen}
    <Banner tone="error">{error}</Banner>
  {/if}
  {#snippet footer()}
    <Button disabled={busy} onclick={() => (blankOpen = false)}>{t("mapping.cancel")}</Button>
    <Button type="submit" form="blank-form" variant="primary" disabled={busy}>
      {t("profiles.blankCreate")}
    </Button>
  {/snippet}
</Modal>

<style>
  .help {
    margin: 0 0 12px;
    color: var(--muted);
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  .list {
    margin: 0 0 4px;
    padding: 0;
    list-style: none;
  }

  .list li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 12px 0;
    border-top: 1px solid var(--rule);
  }

  .title {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    min-width: 0;
  }

  .title strong {
    color: var(--head);
  }

  .title code {
    color: var(--muted);
  }

  .count {
    color: var(--muted);
    font-size: 12.5px;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .blank {
    display: grid;
    grid-template-columns: 6rem minmax(0, 1fr);
    align-items: center;
    gap: 10px 12px;
  }
</style>
