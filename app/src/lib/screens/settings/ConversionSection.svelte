<!-- Settings › Conversion: the default profile, and the files a conversion produces: the
     formats checked at first, where they go, what happens when one exists, and what the
     app does once the conversion is done. -->
<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";

  import type * as api from "$lib/api";
  import { fileName } from "$lib/convert";
  import type { MessageKey } from "$lib/i18n";
  import { t } from "$lib/i18n/current.svelte";
  import { appSettings } from "$lib/settings.svelte";
  import Badge from "$lib/ui/Badge.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import ChoiceChip from "$lib/ui/ChoiceChip.svelte";
  import PathField from "$lib/ui/PathField.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Switch from "$lib/ui/Switch.svelte";
  import DefaultProfile from "./DefaultProfile.svelte";
  import { drawn, save } from "./save.svelte";
  import { DEFAULT_FORMAT_CHOICES, withFormat } from "./sections";
  import SettingRow from "./SettingRow.svelte";

  const settings = $derived(appSettings.settings);
  const nextToInput = $derived(settings.output_folder === null);
  /** The folder shown under the switch: the one in use, else the one chosen last. */
  const folder = $derived(settings.output_folder ?? settings.chosen_folder);

  const FORMAT_LABELS: Record<(typeof DEFAULT_FORMAT_CHOICES)[number], MessageKey> = {
    docx: "settings.formatWord",
    pdf: "settings.formatPdf",
    html: "settings.formatHtml",
  };
  const EXISTING: { value: api.OnExisting; label: MessageKey }[] = [
    { value: "fail", label: "settings.existingAsk" },
    { value: "keep_both", label: "settings.existingNumber" },
    { value: "replace", label: "settings.existingReplace" },
  ];
  const AFTER: { value: api.AfterConversion; label: MessageKey }[] = [
    { value: "show_result", label: "settings.afterResult" },
    { value: "open_file", label: "settings.afterFile" },
    { value: "open_folder", label: "settings.afterFolder" },
    { value: "nothing", label: "settings.afterNothing" },
  ];

  /** Turns "next to the input" on or off; off goes back to the folder chosen last, or asks for one. */
  async function setNextToInput(on: boolean) {
    if (on) await save({ output_folder: null, chosen_folder: folder });
    else if (settings.chosen_folder) await save({ output_folder: settings.chosen_folder });
    else await pickFolder();
  }

  async function pickFolder() {
    const picked = await open({ directory: true, multiple: false, defaultPath: folder ?? undefined });
    if (picked) await save({ output_folder: picked, chosen_folder: picked });
    else drawn.revision += 1;
  }
</script>

{#key drawn.revision}
  <Card title={t("settings.profileHeading")} note={t("settings.profileHelp")}>
    <DefaultProfile />
  </Card>

  <Card title={t("settings.outputHeading")}>
    <SettingRow label={t("settings.formats")} hint={t("settings.formatsHint")}>
      {#snippet children()}
        {#each DEFAULT_FORMAT_CHOICES as format (format)}
          {@const checked = settings.default_formats.includes(format)}
          <ChoiceChip
            {checked}
            disabled={checked && settings.default_formats.length === 1}
            onchange={(on) => save({ default_formats: withFormat(settings.default_formats, format, on) })}
          >
            {t(FORMAT_LABELS[format])}
          </ChoiceChip>
        {/each}
      {/snippet}
    </SettingRow>

    <SettingRow>
      {#snippet children()}
        <Switch checked={nextToInput} onchange={setNextToInput} hint={t("settings.folderHint")}>
          {t("settings.folderSwitch")}
        </Switch>
        {#if !nextToInput && folder}
          <div class="folder">
            <PathField kind="folder" name={fileName(folder)} path={folder}>
              {#if appSettings.missing_folders.includes(folder)}
                <Badge tone="warn">{t("settings.folderMissing")}</Badge>
              {/if}
              <Button size="small" onclick={pickFolder}>{t("settings.folderChoose")}</Button>
            </PathField>
          </div>
        {/if}
      {/snippet}
    </SettingRow>

    <SettingRow label={t("settings.existing")}>
      {#snippet children(labelId)}
        <Select
          labelledby={labelId}
          options={EXISTING.map((choice) => ({ value: choice.value, label: t(choice.label) }))}
          value={settings.on_existing}
          onchange={(value) => save({ on_existing: value as api.OnExisting })}
        />
      {/snippet}
    </SettingRow>

    <SettingRow label={t("settings.after")}>
      {#snippet children(labelId)}
        <Select
          labelledby={labelId}
          options={AFTER.map((choice) => ({ value: choice.value, label: t(choice.label) }))}
          value={settings.after_conversion}
          onchange={(value) => save({ after_conversion: value as api.AfterConversion })}
        />
      {/snippet}
    </SettingRow>
  </Card>
{/key}

<style>
  .folder {
    margin-top: 10px;
  }
</style>
