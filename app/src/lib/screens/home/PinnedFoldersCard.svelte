<!-- Settings › Home › Pinned folders (06-02): a table of the folders with their profile and
     output as plain text, "Edit…" opening the folder's window (06-06), ✕ removing it with
     Undo in a message, and "Pin a folder…". -->
<script lang="ts">
  import { open as chooseFolder } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";

  import type * as api from "#lib/api/home.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import {
    defaultProfileId,
    folderName,
    pinned,
    profileOf,
    reloadPinned,
    themeLabel,
    unpinFolder,
  } from "#lib/pinned.svelte.ts";
  import { findProfile } from "#lib/profiles.svelte.ts";
  import LinkButton from "#lib/ui/LinkButton.svelte";
  import { showFailure } from "#lib/screens/settings/save.svelte.ts";
  import { appSettings } from "#lib/settings.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Card from "#lib/ui/Card.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import IconButton from "#lib/ui/IconButton.svelte";
  import PinDialog from "./PinDialog.svelte";

  let editing = $state(false);
  let path = $state("");
  let folder = $state<api.PinnedFolder | undefined>();

  onMount(() => {
    void reloadPinned().catch(showFailure);
  });

  /** The profile cell: the profile and its organization, or the default profile. */
  function profileCell(pinnedFolder: api.PinnedFolder): { main: string; note: string } {
    const own = profileOf(pinnedFolder);
    if (!own) {
      const id = defaultProfileId();
      return { main: findProfile(id)?.name ?? id, note: t("home.defaultProfile") };
    }
    if (own.theme) return { main: themeLabel(own.id).name, note: t("parts.theme") };
    const profile = findProfile(own.id);
    const lang = own.lang ? ` · ${own.lang.toUpperCase()}` : "";
    return { main: `${profile?.name ?? own.id}${lang}`, note: profile?.organization ?? "" };
  }

  /** The output cell: where the files go, and whether it follows the general setting. */
  function outputCell(output: api.FolderOutput): { main: string; note: string; mono: boolean } {
    if (output.kind === "folder") return { main: output.path, note: t("home.otherFolder"), mono: true };
    if (output.kind === "general") {
      const general = appSettings.settings.output_folder;
      return { main: general ?? t("home.outputBeside"), note: t("home.generalSetting"), mono: general !== null };
    }
    return { main: t("home.outputBeside"), note: "", mono: false };
  }

  function edit(pinnedFolder: api.PinnedFolder) {
    path = pinnedFolder.path;
    folder = pinnedFolder;
    editing = true;
  }

  async function pin() {
    const picked = await chooseFolder({ multiple: false, directory: true });
    if (!picked) return;
    path = picked;
    folder = pinned.folders.find((pinnedFolder) => pinnedFolder.path === picked);
    editing = true;
  }
</script>

<div class="full table">
  <Card title={t("home.pinned")} note={t("home.pinnedNote")}>
    {#if pinned.folders.length === 0}
      <p class="empty">{t("home.noPinned")}</p>
    {:else}
      <table>
        <thead>
          <tr>
            <th>{t("home.folder")}</th>
            <th>{t("home.profile")}</th>
            <th>{t("home.output")}</th>
            <th><span class="sr-only">{t("home.edit")}</span></th>
          </tr>
        </thead>
        <tbody>
          {#each pinned.folders as pinnedFolder (pinnedFolder.path)}
            {@const name = folderName(pinnedFolder.path)}
            {@const profile = profileCell(pinnedFolder)}
            {@const output = outputCell(pinnedFolder.output)}
            <tr>
              <td>
                <span class="folder">
                  <Icon name="folder" />
                  <span class="texts">
                    <span class="main">{name}</span>
                    <span class="note mono">{pinnedFolder.path}</span>
                  </span>
                </span>
              </td>
              <td>
                <span class="main">{profile.main}</span>
                {#if profile.note}<span class="note">{profile.note}</span>{/if}
              </td>
              <td>
                <span class="main" class:mono={output.mono}>{output.main}</span>
                {#if output.note}<span class="note">{output.note}</span>{/if}
              </td>
              <td class="actions">
                <Button size="small" aria-label={t("home.editFolder", { name })} onclick={() => edit(pinnedFolder)}>
                  {t("home.edit")}
                </Button>
                <IconButton
                  icon="close"
                  size="small"
                  label={t("home.unpinFolder", { name })}
                  onclick={() => void unpinFolder(pinnedFolder.path).catch(showFailure)}
                />
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
    <div class="add">
      <LinkButton onclick={pin}>{t("home.pinFolder")}</LinkButton>
    </div>
  </Card>
</div>

{#if editing}
  <PinDialog bind:open={editing} {path} {folder} />
{/if}

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }

  th {
    padding: 6px 8px;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-align: left;
    text-transform: uppercase;
  }

  th:last-child {
    width: 130px;
  }

  td {
    padding: 8px;
    border-top: 1px solid var(--rule);
    vertical-align: middle;
  }

  .folder {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    color: var(--jade);
  }

  .texts {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .main,
  .note {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .main {
    color: var(--head);
    font-size: 13px;
    font-weight: 500;
  }

  .main.mono {
    font-size: 12px;
  }

  .note {
    color: var(--muted);
    font-size: 11.5px;
  }

  .actions {
    text-align: right;
    white-space: nowrap;
  }

  .actions :global(button) {
    vertical-align: middle;
  }

  .empty {
    margin: 0;
    color: var(--muted);
    font-size: 13px;
  }

  .add {
    margin-top: 10px;
  }

  /* T0: the profile and output under the folder, as in the design at 900 px. */
  @media (max-width: 1099.98px) {
    thead {
      display: none;
    }

    tr {
      display: grid;
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr) auto;
      border-top: 1px solid var(--rule);
    }

    td {
      border-top: 0;
    }

    td:first-child {
      grid-column: 1 / 3;
    }

    td.actions {
      grid-column: 3;
      grid-row: 1;
    }
  }
</style>
