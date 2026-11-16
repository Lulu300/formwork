<!-- Settings › Advanced › Formwork: the version; automatic updates, disabled until a later
     version (D1: no network code in V3); export and import of the settings; reset. -->
<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";

  import * as api from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import { useSettings } from "$lib/settings.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import Switch from "$lib/ui/Switch.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";
  import ActionBar from "./ActionBar.svelte";
  import { exportSettingsFile } from "./exports";
  import LinkButton from "./LinkButton.svelte";
  import ResetDialog from "./ResetDialog.svelte";
  import { showFailure } from "./save.svelte";
  import SettingRow from "./SettingRow.svelte";

  let version = $state("");
  let resetting = $state(false);

  void api.appVersion().then((value) => (version = value), () => undefined);

  async function importFile() {
    const from = await open({
      multiple: false,
      directory: false,
      filters: [{ name: t("settings.settingsFilter"), extensions: ["json"] }],
    });
    if (!from) return;
    try {
      const loaded = await api.importSettings(from);
      await useSettings(loaded);
      const missing = loaded.missing_folders.length;
      showToast({
        message: missing
          ? t("settings.settingsImportedMissing", { count: missing })
          : t("settings.settingsImported"),
      });
    } catch (failure) {
      showFailure(failure);
    }
  }
</script>

<Card title={t("settings.aboutHeading")}>
  <SettingRow label={t("settings.version", { version })} hint={t("settings.updatesLater")}>
    {#snippet children()}
      <Button size="small" disabled>{t("settings.updatesCheck")}</Button>
    {/snippet}
  </SettingRow>
  <SettingRow>
    {#snippet children()}
      <Switch checked={false} disabled>{t("settings.updatesAuto")}</Switch>
    {/snippet}
  </SettingRow>

  <ActionBar>
    <Button size="small" onclick={() => exportSettingsFile().catch(showFailure)}>
      {t("settings.settingsExport")}
    </Button>
    <Button size="small" onclick={importFile}>{t("settings.settingsImport")}</Button>
    {#snippet end()}
      <LinkButton warn onclick={() => (resetting = true)}>{t("settings.reset")}</LinkButton>
    {/snippet}
  </ActionBar>
</Card>

<ResetDialog bind:open={resetting} />
