<!-- The Settings screen (SPEC §14): appearance (theme, dark variant, interface size),
     default profile, PDF engine, output folder, UI language. Each change is saved at once
     and applies at once. The full Settings layout comes later (WP-41). -->
<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";

  import * as api from "$lib/api";
  import { type DarkVariant, type Theme, UI_SCALES, snapScale } from "$lib/appearance";
  import { onMac } from "$lib/appearance.svelte";
  import { ENGINE_NAMES, fileName } from "$lib/convert";
  import type { MessageKey } from "$lib/i18n";
  import { t } from "$lib/i18n/current.svelte";
  import { profileList } from "$lib/profiles.svelte";
  import { type AppSettings, appSettings, changeSettings, loadSettings } from "$lib/settings.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import PathField from "$lib/ui/PathField.svelte";
  import RadioCard from "$lib/ui/RadioCard.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Switch from "$lib/ui/Switch.svelte";

  interface Props {
    /** The screen is the one shown: the settings and the engines are read again on each opening. */
    active: boolean;
  }

  let { active }: Props = $props();

  /** The engines found on this computer; `null` while looking. */
  let engines = $state<api.PdfEngine[] | null>(null);
  let error = $state<string | null>(null);
  /** Changes when a save fails, so the controls are drawn again from the settings in effect. */
  let revision = $state(0);

  const settings = $derived(appSettings.settings);
  // `default` is what "Built-in default" stands for.
  const profileOptions = $derived([
    { value: "", label: t("settings.builtInDefault") },
    ...profileList.profiles
      .filter((profile) => profile.id !== "default")
      .map((profile) => ({ value: profile.id, label: `${profile.name} (${profile.id})` })),
  ]);
  const ENGINES: api.PdfEngine[] = ["word", "libreoffice"];
  const THEMES: { value: Theme; label: MessageKey }[] = [
    { value: "auto", label: "settings.themeAuto" },
    { value: "light", label: "settings.themeLight" },
    { value: "dark", label: "settings.themeDark" },
    { value: "oled", label: "settings.themeOled" },
  ];
  const SCALE_LABELS: MessageKey[] = [
    "settings.scaleSmall",
    "settings.scaleNormal",
    "settings.scaleLarge",
    "settings.scaleVeryLarge",
  ];
  const key = onMac ? "⌘" : "Ctrl";

  $effect(() => {
    if (active) untrack(refresh);
  });

  async function refresh() {
    engines = null;
    error = null;
    await loadSettings().catch(show);
    engines = await api.pdfEngines().catch(() => []);
  }

  function show(failure: unknown) {
    error = t("error.prefix", { message: api.commandError(failure).message });
  }

  /**
   * Saves a change. On failure the error is shown, and the controls go back to the settings
   * in effect, which the failed change left untouched.
   */
  async function change(update: Partial<AppSettings>) {
    error = null;
    try {
      await changeSettings(update);
    } catch (failure) {
      show(failure);
      revision += 1;
    }
  }

  async function pickFolder() {
    const folder = await open({
      directory: true,
      multiple: false,
      defaultPath: settings.output_folder ?? undefined,
    });
    if (folder) await change({ output_folder: folder });
    else revision += 1;
  }
</script>

<div class="screen settings">
  {#if appSettings.unreadable}
    <Banner tone="warn">{t("settings.unreadable", { path: appSettings.file })}</Banner>
  {/if}

  {#key revision}
    <div class="cards">
      <div class="wide">
        <Card title={t("settings.appearanceHeading")}>
          <div class="setting">
            <div class="text">
              <p class="name" id="theme-label">{t("settings.themeLabel")}</p>
              <p class="hint">{t("settings.themeHint")}</p>
            </div>
          </div>
          <div class="themes" role="radiogroup" aria-labelledby="theme-label">
            {#each THEMES as theme (theme.value)}
              <RadioCard
                name="theme"
                checked={settings.theme === theme.value}
                onselect={() => change({ theme: theme.value })}
              >
                {#snippet picture()}
                  <span class="mini {theme.value}" aria-hidden="true">
                    <span class="dots"><span></span><span></span><span></span></span>
                    <span class="line"></span>
                    <span class="line short"></span>
                    <span class="go"></span>
                  </span>
                {/snippet}
                {t(theme.label)}
              </RadioCard>
            {/each}
          </div>

          <div class="setting">
            <div class="text">
              <p class="name" id="dark-variant-label">{t("settings.darkVariantLabel")}</p>
              <p class="hint">{t("settings.darkVariantHint")}</p>
            </div>
            <SegmentedControl
              labelledby="dark-variant-label"
              options={[
                { value: "dark" as DarkVariant, label: t("settings.themeDark") },
                { value: "oled" as DarkVariant, label: t("settings.themeOled") },
              ]}
              value={settings.dark_variant}
              onchange={(dark_variant) => change({ dark_variant })}
            />
          </div>

          <div class="setting">
            <div class="text">
              <p class="name" id="scale-label">{t("settings.scaleLabel")}</p>
              <p class="hint">{t("settings.scaleHint", { plus: `${key} +`, minus: `${key} −` })}</p>
            </div>
            <SegmentedControl
              labelledby="scale-label"
              options={UI_SCALES.map((scale, index) => ({ value: scale as number, label: t(SCALE_LABELS[index]) }))}
              value={snapScale(settings.ui_scale)}
              onchange={(ui_scale) => change({ ui_scale })}
            />
          </div>
        </Card>
      </div>

      <Card title={t("settings.profileHeading")}>
        <label class="name" for="default-profile">{t("settings.profileLabel")}</label>
        <Select
          id="default-profile"
          options={profileOptions}
          value={settings.default_profile ?? ""}
          onchange={(id) => change({ default_profile: id || null })}
        />
        {#if appSettings.missing_profile}
          <p class="hint" role="status">
            {t("settings.profileGone", { id: appSettings.missing_profile })}
          </p>
        {/if}
        <p class="hint">{t("settings.profileHelp")}</p>
      </Card>

      <Card title={t("settings.engineHeading")}>
        <fieldset>
          <legend class="hint">{t("settings.engineHelp")}</legend>
          <label class="check">
            <input
              type="radio"
              name="pdf-engine"
              checked={settings.pdf_engine === null}
              onchange={() => change({ pdf_engine: null })}
            />
            {t("settings.engineAuto")}
          </label>
          {#each ENGINES as engine (engine)}
            {@const found = engines?.includes(engine) ?? false}
            <label class="check">
              <input
                type="radio"
                name="pdf-engine"
                checked={settings.pdf_engine === engine}
                disabled={!found}
                onchange={() => change({ pdf_engine: engine })}
              />
              {ENGINE_NAMES[engine]}
              <span class="state">
                {engines === null
                  ? t("settings.engineLooking")
                  : t(found ? "settings.engineFound" : "settings.engineMissing")}
              </span>
            </label>
          {/each}
        </fieldset>
      </Card>

      <Card title={t("settings.folderHeading")}>
        <Switch
          checked={settings.output_folder === null}
          onchange={(nextToInput) => (nextToInput ? change({ output_folder: null }) : pickFolder())}
        >
          {t("settings.folderSwitch")}
        </Switch>
        {#if settings.output_folder}
          <div class="folder">
            <PathField kind="folder" name={fileName(settings.output_folder)} path={settings.output_folder}>
              <Button onclick={pickFolder}>{t("settings.folderChoose")}</Button>
            </PathField>
          </div>
        {/if}
      </Card>

      <Card title={t("settings.languageHeading")}>
        <label class="name" for="language">{t("settings.languageLabel")}</label>
        <Select
          id="language"
          options={[
            { value: "", label: t("settings.languageSystem") },
            // Each language is named in itself.
            { value: "en", label: "English" },
            { value: "fr", label: "Français" },
          ]}
          value={settings.language ?? ""}
          onchange={(language) => change({ language: (language || null) as AppSettings["language"] })}
        />
      </Card>
    </div>
  {/key}

  <div aria-live="polite">
    {#if error}
      <Banner tone="error">{error}</Banner>
    {/if}
  </div>
</div>

<style>
  .settings {
    max-width: var(--settings-max);
  }

  .cards {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-items: start;
    gap: var(--gap);
  }

  .wide {
    grid-column: 1 / -1;
  }

  .setting {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    margin-top: 14px;
  }

  .setting:first-child {
    margin-top: 0;
  }

  .text {
    min-width: 0;
  }

  .name {
    display: block;
    margin: 0 0 6px;
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
  }

  .setting .name {
    margin: 0;
  }

  .hint {
    margin: 6px 0 0;
    color: var(--muted);
    font-size: 12px;
  }

  .setting .hint {
    margin-top: 2px;
  }

  .themes {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-top: 10px;
  }

  /* A small window in the colours of each theme; Automatic is half light, half dark. */
  .mini {
    position: relative;
    display: block;
    height: 100%;
    padding: 18% 10% 0;
    border-radius: 6px;
    background: #fcfcfa;
    box-shadow: inset 0 0 0 1px #d5ded9;
  }

  .mini.dark {
    background: #171918;
    box-shadow: inset 0 0 0 1px #373b39;
  }

  .mini.oled {
    background: #000000;
    box-shadow: inset 0 0 0 1px #2a2a2a;
  }

  .mini.auto {
    background: linear-gradient(115deg, #fcfcfa 0 55%, #171918 55% 100%);
  }

  /* The three window buttons, as in the design. */
  .mini .dots {
    position: absolute;
    top: 8%;
    left: 7%;
    display: flex;
    gap: 3px;
  }

  .mini .dots span {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: #ff5f57;
  }

  .mini .dots span:nth-child(2) {
    background: #febc2e;
  }

  .mini .dots span:nth-child(3) {
    background: #28c840;
  }

  .mini .line {
    display: block;
    width: 70%;
    height: 7%;
    margin-bottom: 6%;
    border-radius: 2px;
    background: #184f44;
  }

  .mini .line.short {
    width: 45%;
    background: #a9b6b0;
  }

  .mini:is(.dark, .oled) .line {
    background: #8fe0b4;
  }

  .mini:is(.dark, .oled) .line.short {
    background: #444947;
  }

  .mini .go {
    position: absolute;
    right: 10%;
    bottom: 12%;
    width: 22%;
    height: 12%;
    border-radius: 2px;
    background: #6fa888;
  }

  fieldset {
    margin: 0;
    padding: 0;
    border: 0;
  }

  legend {
    padding: 0;
    margin: 0 0 8px;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 9px;
    margin-top: 8px;
    font-size: 13.5px;
  }

  .state {
    color: var(--muted);
    font-size: 12px;
  }

  .folder {
    margin-top: 12px;
  }
</style>
