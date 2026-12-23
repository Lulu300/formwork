<!-- "Reset all settings" (design 08-18): every setting goes back to its default; the
     profiles, the profile folder and the history stay. Offers to export the settings first. -->
<script lang="ts">
  import * as api from "#lib/api/settings.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { useSettings } from "#lib/settings.svelte.ts";
  import Banner from "#lib/ui/Banner.svelte";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import { showToast } from "#lib/ui/toasts.svelte.ts";
  import { exportSettingsFile } from "./exports";
  import LinkButton from "#lib/ui/LinkButton.svelte";
  import { showFailure } from "./save.svelte";

  interface Props {
    open: boolean;
  }

  let { open = $bindable() }: Props = $props();

  let busy = $state(false);

  async function reset() {
    busy = true;
    try {
      await useSettings(await api.resetSettings());
      open = false;
      showToast({ message: t("settings.resetDone") });
    } catch (failure) {
      showFailure(failure);
    } finally {
      busy = false;
    }
  }

  async function exportFirst() {
    await exportSettingsFile().catch(showFailure);
  }
</script>

<Modal bind:open title={t("settings.resetTitle")}>
  <p class="text">{t("settings.resetText")}</p>
  <Banner>{t("settings.resetKept")}</Banner>

  {#snippet footer()}
    <span class="first"><LinkButton onclick={exportFirst}>{t("settings.resetExportFirst")}</LinkButton></span>
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button variant="destructive" disabled={busy} onclick={reset}>{t("settings.resetConfirm")}</Button>
  {/snippet}
</Modal>

<style>
  .text {
    margin: 0;
    font-size: 13.5px;
    line-height: 1.5;
  }

  .first {
    margin-right: auto;
  }
</style>
