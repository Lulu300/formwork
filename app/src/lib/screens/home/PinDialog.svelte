<!-- The window of a pinned folder: "Pin “…”" after a folder is chosen or dropped (08-05),
     and "Edit…" from Settings (06-06), with the same choices: the default profile or one
     for this folder (and its language), and where the files go: next to the original, the
     general output folder, or another folder. Editing also offers to remove the folder. -->
<script lang="ts">
  import { open as chooseFolder } from "@tauri-apps/plugin-dialog";

  import type * as api from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import { folderName, pinFolder, unpinFolder } from "$lib/pinned.svelte";
  import { findProfile, profileList } from "$lib/profiles.svelte";
  import { languageName } from "$lib/profiles";
  import ProfileCover from "$lib/screens/profiles/ProfileCover.svelte";
  import LinkButton from "$lib/screens/settings/LinkButton.svelte";
  import RadioRow from "$lib/screens/settings/RadioRow.svelte";
  import { showFailure } from "$lib/screens/settings/save.svelte";
  import { appSettings } from "$lib/settings.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import Select from "$lib/ui/Select.svelte";
  import { type PinChoices, pinChoices, pinnedFrom, profileTitle } from "./home";

  interface Props {
    /** The window is shown. */
    open: boolean;
    /** The folder to pin or edit. */
    path: string;
    /** The pinned folder being edited; absent to pin `path`. */
    folder?: api.PinnedFolder;
    /** Runs once the folder is pinned or saved. */
    onsaved?: () => void;
  }

  let { open = $bindable(), path, folder, onsaved }: Props = $props();

  const id = $props.id();
  let choices = $state<PinChoices>(pinChoices());
  let busy = $state(false);

  $effect(() => {
    if (open) choices = pinChoices(folder);
  });

  const result = $derived(pinnedFrom(path, choices));
  const defaultId = $derived(appSettings.settings.default_profile ?? "default");
  const chosen = $derived(choices.profileId ? findProfile(choices.profileId) : undefined);
  const uiLanguage = () => document.documentElement.lang || "en";

  function pickProfile(profileId: string) {
    choices.profileId = profileId;
    if (choices.lang && !findProfile(profileId)?.variants[choices.lang]) choices.lang = null;
  }

  function useFolderProfile() {
    choices.profile = "folder";
    choices.profileId ??= defaultId;
  }

  async function pickOutput() {
    const picked = await chooseFolder({ directory: true, multiple: false, defaultPath: choices.outputPath ?? path });
    if (picked) {
      choices.outputPath = picked;
      choices.output = "folder";
    }
  }

  async function save() {
    if (!result) return;
    busy = true;
    try {
      await pinFolder(result);
      open = false;
      onsaved?.();
    } catch (failure) {
      showFailure(failure);
    } finally {
      busy = false;
    }
  }

  async function unpin() {
    open = false;
    await unpinFolder(path).catch(showFailure);
  }
</script>

<Modal
  bind:open
  title={folder ? folderName(path) : t("home.pinTitle", { name: folderName(path) })}
  subtitle={path}
  width="wide"
>
  <p class="caption">{t("home.profile")}</p>
  <div class="group" role="radiogroup" aria-label={t("home.profile")}>
    <RadioRow
      name="{id}-profile"
      checked={choices.profile === "default"}
      onselect={() => (choices.profile = "default")}
      label={t("home.defaultProfile")}
      hint={t("home.profileDefaultHint", { name: profileTitle(findProfile(defaultId), defaultId) })}
    />
    <RadioRow
      name="{id}-profile"
      checked={choices.profile === "folder"}
      onselect={useFolderProfile}
      label={t("home.profileFolder")}
      hint={t("home.profileFolderHint")}
    />
    {#if choices.profile === "folder"}
      <div class="chosen">
        {#if chosen}
          <div class="cover">
            <ProfileCover id={chosen.id} lang={choices.lang ?? chosen.default_lang} name={chosen.name} />
          </div>
        {/if}
        <div class="pickers">
          <span class="sr-only" id="{id}-profile-label">{t("home.profile")}</span>
          <Select
            labelledby="{id}-profile-label"
            options={profileList.profiles.map((profile) => ({
              value: profile.id,
              label: profileTitle(profile, profile.id),
            }))}
            value={choices.profileId ?? ""}
            onchange={pickProfile}
          />
          {#if chosen}
            <span class="sr-only" id="{id}-lang-label">{t("home.language")}</span>
            <Select
              labelledby="{id}-lang-label"
              options={[
                { value: "", label: t("home.documentLanguage") },
                ...Object.keys(chosen.variants).map((lang) => ({
                  value: lang,
                  label: `${lang.toUpperCase()} · ${languageName(lang, uiLanguage())}`,
                })),
              ]}
              value={choices.lang ?? ""}
              onchange={(lang) => (choices.lang = lang || null)}
            />
          {/if}
        </div>
      </div>
    {/if}
  </div>

  <p class="caption">{t("home.outputs")}</p>
  <div class="group" role="radiogroup" aria-label={t("home.outputs")}>
    <RadioRow
      name="{id}-output"
      checked={choices.output === "beside"}
      onselect={() => (choices.output = "beside")}
      label={t("home.outputBeside")}
      hint=""
    />
    <RadioRow
      name="{id}-output"
      checked={choices.output === "general"}
      onselect={() => (choices.output = "general")}
      label={t("home.outputGeneral")}
      hint={appSettings.settings.output_folder ?? `${t("home.outputBeside")} · ${t("home.generalSetting")}`}
    />
    <RadioRow
      name="{id}-output"
      checked={choices.output === "folder"}
      onselect={() => (choices.output = "folder")}
      label={t("home.outputFolder")}
      hint={choices.outputPath ?? t("home.noFolder")}
    >
      <Button size="small" onclick={pickOutput}>{t("home.chooseFolder")}</Button>
    </RadioRow>
  </div>

  {#snippet footer()}
    {#if folder}
      <span class="remove"><LinkButton warn onclick={unpin}>{t("home.unpin")}</LinkButton></span>
    {/if}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button variant="primary" disabled={!result || busy} onclick={save}>
      {folder ? t("home.save") : t("home.pin")}
    </Button>
  {/snippet}
</Modal>

<style>
  .caption {
    margin: 4px 0 -2px;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .chosen {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 1px var(--line-in);
  }

  .cover {
    flex: none;
    width: 40px;
  }

  .pickers {
    display: grid;
    flex: 1;
    grid-template-columns: minmax(0, 1fr) minmax(0, 180px);
    gap: 8px;
    min-width: 0;
  }

  .remove {
    margin-right: auto;
  }
</style>
