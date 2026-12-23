<!-- "Change the profile folder" (design 08-16): the new folder and how many profiles it
     holds, then use it as it is, copy my profiles there or move them. When both folders
     hold a profile id, the window asks for each one: mine replaces theirs, or the folder
     keeps its own. -->
<script lang="ts">
  import type { Warning } from "#lib/api/results.ts";
  import type { FolderChange, FolderChoice, FolderMode } from "#lib/api/settings.ts";
  import * as settingsApi from "#lib/api/settings.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import Banner from "#lib/ui/Banner.svelte";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import RadioRow from "./RadioRow.svelte";
  import { showFailure } from "./save.svelte";

  interface Props {
    /** The window is shown. */
    open: boolean;
    /** The folder to change to. */
    target: string;
    /** How many profiles the current folder holds. */
    mine: number;
    /** Runs after the folder changed, with the outcome and how the profiles went there. */
    onchanged: (
      change: Extract<FolderChange, { status: "changed" }>,
      mode: FolderMode,
      warnings: Warning[],
    ) => void;
  }

  let { open = $bindable(), target, mine, onchanged }: Props = $props();

  let mode = $state<FolderMode>("use_as_is");
  /** How many profiles the new folder holds; `null` while counting. */
  let theirs = $state<number | null>(null);
  /** The ids in both folders and the choice for each, once the first try found them. */
  let conflicts = $state<Record<string, FolderChoice> | null>(null);
  let busy = $state(false);

  $effect(() => {
    if (!open) return;
    mode = "use_as_is";
    conflicts = null;
    theirs = null;
    void settingsApi.installedProfiles(target).then(
      (ids) => (theirs = ids.length),
      () => (theirs = 0),
    );
  });

  const MODES = $derived<{ value: FolderMode; name: string; hint: string }[]>([
    { value: "use_as_is", name: t("settings.folderUseAsIs"), hint: t("settings.folderUseAsIsHint", { count: mine }) },
    { value: "copy", name: t("settings.folderCopy", { count: mine }), hint: t("settings.folderCopyHint") },
    { value: "move", name: t("settings.folderMove", { count: mine }), hint: t("settings.folderMoveHint") },
  ]);

  async function change() {
    busy = true;
    try {
      const result = await settingsApi.changeProfilesDir(target, mode, conflicts ?? {});
      if (result.value.status === "conflicts") {
        conflicts = Object.fromEntries(result.value.ids.map((id) => [id, "keep" as const]));
      } else {
        open = false;
        onchanged(result.value, mode, result.warnings);
      }
    } catch (failure) {
      showFailure(failure);
    } finally {
      busy = false;
    }
  }
</script>

<Modal bind:open title={t("settings.folderDialogTitle")} width="wide">
  <p class="target mono">{target}</p>
  {#if theirs !== null}
    <Banner>
      {theirs === 0 ? t("settings.folderEmpty") : t("settings.folderHolds", { count: theirs })}
    </Banner>
  {/if}

  {#if conflicts}
    <p class="question">{t("settings.folderConflicts")}</p>
    <ul class="conflicts">
      {#each Object.keys(conflicts) as id (id)}
        <li>
          <span class="mono" id="conflict-{id}">{id}</span>
          <SegmentedControl
            labelledby="conflict-{id}"
            options={[
              { value: "replace" as FolderChoice, label: t("settings.folderReplaceMine") },
              { value: "keep" as FolderChoice, label: t("settings.folderKeepTheirs") },
            ]}
            value={conflicts[id]}
            onchange={(choice) => conflicts && (conflicts[id] = choice)}
          />
        </li>
      {/each}
    </ul>
  {:else}
    <div class="modes" role="radiogroup" aria-label={t("settings.folderDialogTitle")}>
      {#each MODES as option (option.value)}
        <RadioRow
          name="folder-mode"
          checked={mode === option.value}
          disabled={mine === 0 && option.value !== "use_as_is"}
          onselect={() => (mode = option.value)}
          label={option.name}
          hint={option.hint}
        />
      {/each}
    </div>
  {/if}

  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button variant="primary" disabled={busy} onclick={change}>{t("settings.folderConfirm")}</Button>
  {/snippet}
</Modal>

<style>
  .target {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .question {
    margin: 0;
    font-size: 13px;
  }

  .conflicts {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .conflicts li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 6px 0;
    border-top: 1px solid var(--rule);
  }

  .modes {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
</style>
