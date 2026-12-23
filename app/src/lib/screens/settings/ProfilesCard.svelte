<!-- Settings › Advanced › Profiles: the profile folder with "Open" and "Change…"
     (read-only, without "Change…", when FORMWORK_HOME is set), and every profile at once:
     export, import and delete. -->
<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";

  import type { Warning } from "#lib/api/results.ts";
  import type { FolderMode, ProfilesFolder } from "#lib/api/settings.ts";
  import * as settingsApi from "#lib/api/settings.ts";
  import { fileName } from "#lib/convert.ts";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { importProfileFile, profileList, reloadProfiles } from "#lib/profiles.svelte.ts";
  import Banner from "#lib/ui/Banner.svelte";
  import Button from "#lib/ui/Button.svelte";
  import Card from "#lib/ui/Card.svelte";
  import PathField from "#lib/ui/PathField.svelte";
  import { showToast } from "#lib/ui/toasts.svelte.ts";
  import DeleteAllDialog from "./DeleteAllDialog.svelte";
  import ActionBar from "./ActionBar.svelte";
  import { exportEveryProfile } from "./exports";
  import FolderDialog from "./FolderDialog.svelte";
  import LinkButton from "#lib/ui/LinkButton.svelte";
  import { showFailure } from "./save.svelte";

  interface Props {
    /** The section is shown: the folder is read again each time. */
    active: boolean;
  }

  let { active }: Props = $props();

  let folder = $state<ProfilesFolder | null>(null);
  let target = $state("");
  let changing = $state(false);
  let deleting = $state(false);

  /** The installed profiles, without the built-in default. */
  const installed = $derived(profileList.profiles.length - (profileList.builtInDefault ? 1 : 0));

  $effect(() => {
    if (active) untrack(() => void refresh());
  });

  async function refresh() {
    folder = await settingsApi.profilesFolder().catch(() => null);
  }

  async function pickFolder() {
    const picked = await open({ directory: true, multiple: false, defaultPath: folder?.dir });
    if (!picked || picked === folder?.dir) return;
    target = picked;
    changing = true;
  }

  const CHANGED: Record<FolderMode, MessageKey> = {
    use_as_is: "settings.folderChanged",
    copy: "settings.folderChangedCopied",
    move: "settings.folderChangedMoved",
  };

  async function changed(change: { copied: string[] }, mode: FolderMode, warnings: Warning[]) {
    await refresh();
    await reloadProfiles().catch(showFailure);
    showToast({
      message: [
        t(CHANGED[mode], { count: change.copied.length }),
        ...warnings.map((warning) => `${warning.id}: ${warning.message}`),
      ].join("\n"),
    });
  }

  async function importFile() {
    try {
      // The import window says what it installed.
      await importProfileFile();
    } catch (failure) {
      showFailure(failure);
    }
  }
</script>

<Card title={t("settings.profilesHeading")}>
  <div class="label">
    <span class="name">{t("settings.profilesFolder")}</span>
    <span class="hint">{t("settings.profilesFolderHint")}</span>
  </div>
  {#if folder}
    <PathField kind="folder" name={fileName(folder.dir)} path={folder.dir}>
      <Button size="small" disabled={!!folder.problem} onclick={() => settingsApi.openProfilesDir().catch(showFailure)}>
        {t("settings.profilesOpen")}
      </Button>
      {#if !folder.fixed}
        <Button size="small" onclick={pickFolder}>{t("settings.profilesChange")}</Button>
      {/if}
    </PathField>
    {#if folder.fixed}<p class="hint fixed">{t("settings.profilesFixed")}</p>{/if}
    {#if folder.problem}<Banner tone="warn">{folder.problem}</Banner>{/if}
  {/if}

  <ActionBar>
    <Button size="small" disabled={installed === 0} onclick={() => exportEveryProfile().catch(showFailure)}>
      {t("settings.profilesExportAll")}
    </Button>
    <Button size="small" onclick={importFile}>{t("settings.profilesImport")}</Button>
    {#snippet end()}
      <LinkButton warn disabled={installed === 0} onclick={() => (deleting = true)}>
        {t("settings.profilesDeleteAll")}
      </LinkButton>
    {/snippet}
  </ActionBar>
</Card>

{#if folder}
  <FolderDialog bind:open={changing} {target} mine={installed} onchanged={changed} />
{/if}
<DeleteAllDialog bind:open={deleting} count={installed} />

<style>
  .label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin-bottom: 8px;
  }

  .name {
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
  }

  .hint {
    color: var(--muted);
    font-size: 12px;
    line-height: 1.35;
  }

  .fixed {
    margin: 6px 0 0;
  }
</style>
