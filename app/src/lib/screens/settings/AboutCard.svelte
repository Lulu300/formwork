<!-- Settings › Advanced › Formwork: the version, "Check" and the check for updates at start
     (the one network call of the app); export and import of the settings; reset. -->
<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";

  import * as api from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import { appVersion } from "$lib/probes";
  import { appSettings, useSettings } from "$lib/settings.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import Switch from "$lib/ui/Switch.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";
  import { checkNow } from "$lib/updates.svelte";
  import ActionBar from "./ActionBar.svelte";
  import { exportSettingsFile } from "./exports";
  import LinkButton from "./LinkButton.svelte";
  import ResetDialog from "./ResetDialog.svelte";
  import { save, showFailure } from "./save.svelte";
  import SettingRow from "./SettingRow.svelte";

  let version = $state("");
  let resetting = $state(false);
  let checking = $state(false);

  void appVersion().then((value) => (version = value), () => undefined);

  /** Checks now and says the result; a newer version shows the banner too. */
  async function check() {
    checking = true;
    try {
      const offer = await checkNow();
      showToast({
        message: offer
          ? t("settings.updatesFound", { version: offer.version })
          : t("settings.updatesCurrent", { version }),
      });
    } catch {
      showToast({ message: t("settings.updatesFailed") });
    } finally {
      checking = false;
    }
  }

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
  <SettingRow label={t("settings.version", { version })} hint={t("settings.updatesHint")}>
    {#snippet children()}
      <Button size="small" disabled={checking} onclick={check}>
        {checking ? t("settings.updatesChecking") : t("settings.updatesCheck")}
      </Button>
    {/snippet}
  </SettingRow>
  <SettingRow>
    {#snippet children()}
      <Switch
        checked={appSettings.settings.check_updates}
        onchange={(check_updates) => save({ check_updates })}
      >
        {t("settings.updatesAuto")}
      </Switch>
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
