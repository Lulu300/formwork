<!-- Settings › Home › Recent files › History: "Clear history…" asks first (08-15); the files
     themselves stay on disk. -->
<script lang="ts">
  import { clearHistory } from "#lib/history.svelte.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { reloadStates } from "#lib/pinned.svelte.ts";
  import SettingRow from "#lib/screens/settings/SettingRow.svelte";
  import { showFailure } from "#lib/screens/settings/save.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import { confirm } from "#lib/ui/alerts.svelte.ts";
  import { showToast } from "#lib/ui/toasts.svelte.ts";

  async function clear() {
    const sure = await confirm({
      title: t("home.clearTitle"),
      message: t("home.clearText"),
      confirmLabel: t("home.clearConfirm"),
    });
    if (!sure) return;
    try {
      await clearHistory();
      await reloadStates();
      showToast({ message: t("home.cleared") });
    } catch (failure) {
      showFailure(failure);
    }
  }
</script>

<SettingRow label={t("home.history")} hint={t("home.historyHint")}>
  {#snippet children(labelId)}
    <Button aria-describedby={labelId} onclick={clear}>{t("home.clearHistory")}</Button>
  {/snippet}
</SettingRow>
