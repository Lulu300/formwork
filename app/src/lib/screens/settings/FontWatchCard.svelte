<!-- Settings › Advanced › ONLYOFFICE fonts: the font watch (PDF-16). It shows the folders
     watched by default and lets the user add others, or turn the watch off. -->
<script lang="ts">
  import { untrack } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";

  import { fileName } from "#lib/convert.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { defaultFontFolders } from "#lib/probes.ts";
  import { appSettings } from "#lib/settings.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Card from "#lib/ui/Card.svelte";
  import PathField from "#lib/ui/PathField.svelte";
  import Switch from "#lib/ui/Switch.svelte";
  import { drawn, save, showFailure } from "./save.svelte";
  import SettingRow from "./SettingRow.svelte";

  interface Props {
    /** The section is shown: the default folders are read the first time. */
    active: boolean;
  }

  let { active }: Props = $props();

  const settings = $derived(appSettings.settings);
  let defaults = $state<string[]>([]);
  let read = false;

  $effect(() => {
    if (active && !read) {
      untrack(() => {
        read = true;
        defaultFontFolders().then(
          (folders) => (defaults = folders),
          (failure: unknown) => {
            // Asked again the next time the section is shown.
            read = false;
            showFailure(failure);
          },
        );
      });
    }
  });

  async function add() {
    const picked = await open({ directory: true, multiple: false });
    if (picked && !settings.font_folders.includes(picked)) {
      await save({ font_folders: [...settings.font_folders, picked] });
    }
  }
</script>

{#key drawn.revision}
  <Card title={t("settings.fontsHeading")} note={t("settings.fontsNote")}>
    <SettingRow>
      <Switch checked={settings.watch_fonts} onchange={(watch_fonts) => save({ watch_fonts })}>
        {t("settings.fontsWatch")}
      </Switch>
    </SettingRow>
    {#if settings.watch_fonts}
      <SettingRow label={t("settings.fontsDefault")}>
        <div class="folders">
          {#each defaults as folder (folder)}
            <span class="path" title={folder}>{folder}</span>
          {/each}
        </div>
      </SettingRow>
      <SettingRow label={t("settings.fontsAdded")}>
        <div class="folders">
          {#each settings.font_folders as folder (folder)}
            <PathField kind="folder" name={fileName(folder)} path={folder}>
              <Button
                size="small"
                onclick={() => save({ font_folders: settings.font_folders.filter((other) => other !== folder) })}
              >
                {t("settings.fontsRemove")}
              </Button>
            </PathField>
          {/each}
          <Button size="small" onclick={add}>{t("settings.fontsAdd")}</Button>
        </div>
      </SettingRow>
    {/if}
  </Card>
{/key}

<style>
  .folders {
    display: flex;
    flex-direction: column;
    gap: 6px;
    align-items: flex-start;
  }

  .path {
    font-family: var(--font-mono);
    font-size: 11.5px;
    color: var(--muted);
    overflow-wrap: anywhere;
  }
</style>
