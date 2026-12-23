<!-- The window of a pinned folder: "Pin “…”" after a folder is chosen or dropped (08-05),
     and "Edit…" from Settings (06-06), with the same choices: the default profile or one
     for this folder (and its language), and where the files go: next to the original, the
     general output folder, or another folder. Editing also offers to remove the folder.
     The profile menu has the "Outputs" filter of the session, a chip per profile and the
     built-in themes after the profiles. -->
<script lang="ts">
  import { open as chooseFolder } from "@tauri-apps/plugin-dialog";

  import type * as api from "#lib/api/home.ts";
  import PartsChip from "#lib/components/PartsChip.svelte";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { type Parts, familyParts, filterByParts } from "#lib/parts.ts";
  import { builtInThemes, findTheme, outputsFilter } from "#lib/parts.svelte.ts";
  import { defaultProfileId, folderName, pinFolder, unpinFolder } from "#lib/pinned.svelte.ts";
  import { findProfile, profileList } from "#lib/profiles.svelte.ts";
  import { languageName, profileDetails } from "#lib/profiles/list.ts";
  import ThemeCover from "#lib/screens/picker/ThemeCover.svelte";
  import ProfileCover from "#lib/screens/profiles/ProfileCover.svelte";
  import LinkButton from "#lib/ui/LinkButton.svelte";
  import RadioRow from "#lib/screens/settings/RadioRow.svelte";
  import { showFailure } from "#lib/screens/settings/save.svelte.ts";
  import { appSettings } from "#lib/settings.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import Select from "#lib/ui/Select.svelte";
  import { type PinChoices, pinChoices, pinnedFrom, profileLabel } from "./home";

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
  const defaultId = $derived(defaultProfileId());
  const chosen = $derived(choices.profileId && !choices.theme ? findProfile(choices.profileId) : undefined);
  const chosenTheme = $derived(choices.profileId && choices.theme ? findTheme(choices.profileId) : undefined);

  /** The value of a built-in theme in the menu, apart from the profile ids. */
  const THEME_VALUE = "theme:";
  /** What each option of the menu produces, by value. */
  const optionParts = $derived(
    new Map<string, Parts>([
      ...profileList.profiles.map((profile) => [profile.id, familyParts(profile)] as const),
      ...builtInThemes().map((theme) => [THEME_VALUE + theme.id, "theme"] as const),
    ]),
  );
  /** The profiles the filter keeps, the chosen one too, then the built-in themes unless the filter is Word. */
  const profileOptions = $derived([
    ...filterByParts(profileList.profiles, outputsFilter.value, choices.profileId ? [choices.profileId] : []).map(
      (profile) => ({ value: profile.id, label: profile.name, hint: profileDetails(profile) || undefined }),
    ),
    ...(outputsFilter.value === "word" && !choices.theme ? [] : builtInThemes()).map((theme) => ({
      value: THEME_VALUE + theme.id,
      label: theme.name,
      hint: t("parts.builtIn"),
    })),
  ]);

  function pickProfile(value: string) {
    choices.theme = value.startsWith(THEME_VALUE);
    choices.profileId = choices.theme ? value.slice(THEME_VALUE.length) : value;
    if (choices.theme) choices.lang = null;
    else if (choices.lang && !findProfile(value)?.variants[choices.lang]) choices.lang = null;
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
      hint={t("home.profileDefaultHint", { name: profileLabel(findProfile(defaultId), defaultId).name })}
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
        {:else if chosenTheme}
          <div class="cover"><ThemeCover id={chosenTheme.id} name={chosenTheme.name} /></div>
        {/if}
        <div class="pickers">
          <span class="sr-only" id="{id}-profile-label">{t("home.profile")}</span>
          <Select
            labelledby="{id}-profile-label"
            options={profileOptions}
            value={choices.profileId ? (choices.theme ? THEME_VALUE : "") + choices.profileId : ""}
            onchange={pickProfile}
          >
            {#snippet header()}
              <SegmentedControl
                options={[
                  { value: "all", label: t("parts.all") },
                  { value: "word", label: t("parts.word") },
                  { value: "theme", label: t("parts.theme") },
                ]}
                bind:value={outputsFilter.value}
                label={t("parts.filter")}
              />
            {/snippet}
            {#snippet tail(option)}
              {@const parts = optionParts.get(option.value)}
              {#if parts}<PartsChip {parts} />{/if}
            {/snippet}
          </Select>
          {#if chosen && !choices.theme}
            <span class="sr-only" id="{id}-lang-label">{t("home.language")}</span>
            <Select
              labelledby="{id}-lang-label"
              options={[
                { value: "", label: t("home.documentLanguage") },
                ...Object.keys(chosen.variants).map((lang) => ({
                  value: lang,
                  label: `${lang.toUpperCase()} · ${languageName(lang)}`,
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
