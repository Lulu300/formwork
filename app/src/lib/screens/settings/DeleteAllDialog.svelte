<!-- "Delete all profiles" (design 08-17): offers an export first, and asks for a
     confirmation word typed in the UI language. The built-in default stays. -->
<script lang="ts">
  import * as api from "#lib/api/settings.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { reloadProfiles } from "#lib/profiles.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import { showToast } from "#lib/ui/toasts.svelte.ts";
  import { exportEveryProfile } from "./exports";
  import { showFailure } from "./save.svelte";
  import { bundleName, confirmationMatches } from "./sections";

  interface Props {
    open: boolean;
    /** How many profiles are installed. */
    count: number;
  }

  let { open = $bindable(), count }: Props = $props();

  let backup = $state(true);
  let typed = $state("");
  let busy = $state(false);

  const word = $derived(t("settings.deleteAllWord"));
  const ready = $derived(confirmationMatches(typed, word) && !busy);

  $effect(() => {
    if (!open) return;
    backup = true;
    typed = "";
  });

  async function remove() {
    busy = true;
    try {
      if (backup && !(await exportEveryProfile())) return;
      const removed = await api.removeAllProfiles();
      open = false;
      await reloadProfiles();
      showToast({ message: t("settings.profilesDeleted", { count: removed.length }) });
    } catch (failure) {
      showFailure(failure);
    } finally {
      busy = false;
    }
  }
</script>

<Modal bind:open title={t("settings.deleteAllTitle", { count })}>
  <p class="text">{t("settings.deleteAllText")}</p>
  <label class="backup">
    <input type="checkbox" bind:checked={backup} />
    <span>
      {t("settings.deleteAllBackup")}
      <span class="file mono">{bundleName(t("settings.bundleBase"), new Date())}</span>
    </span>
  </label>
  <label class="confirm">
    <span class="caption">{t("settings.deleteAllType", { word })}</span>
    <input type="text" bind:value={typed} autocomplete="off" spellcheck="false" />
  </label>

  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button variant="destructive" disabled={!ready} onclick={remove}>
      {t("settings.deleteAllConfirm", { count })}
    </Button>
  {/snippet}
</Modal>

<style>
  .text {
    margin: 0;
    font-size: 13.5px;
    line-height: 1.5;
  }

  .backup {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    font-size: 13px;
    cursor: pointer;
  }

  .file {
    display: block;
    margin-top: 2px;
    color: var(--muted);
    font-size: 11.5px;
  }

  .confirm {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 6px;
  }

  .caption {
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }
</style>
