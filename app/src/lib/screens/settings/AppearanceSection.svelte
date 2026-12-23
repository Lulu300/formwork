<!-- Settings › Appearance: the theme cards, the dark theme of the automatic theme, the
     interface size, and the interface language, which applies at once. -->
<script lang="ts">
  import { type DarkVariant, type Theme, UI_SCALES, snapScale } from "#lib/appearance.ts";
  import { onMac } from "#lib/appearance.svelte.ts";
  import { type Language, type MessageKey, pickLanguage } from "#lib/i18n/format.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { locale } from "#lib/probes.ts";
  import { appSettings } from "#lib/settings.svelte.ts";
  import Card from "#lib/ui/Card.svelte";
  import RadioCard from "#lib/ui/RadioCard.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import Select from "#lib/ui/Select.svelte";
  import { drawn, save } from "./save.svelte";
  import SettingRow from "./SettingRow.svelte";

  const settings = $derived(appSettings.settings);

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
  // Each language is named in itself.
  const LANGUAGE_NAMES: Record<Language, string> = { en: "English", fr: "Français" };
  const key = onMac ? "⌘" : "Ctrl";

  /** The language the OS asks for, named in the system option. */
  let systemLanguage = $state<Language>("en");
  void locale().then(
    (locale) => (systemLanguage = pickLanguage(locale)),
    () => undefined,
  );
</script>

{#key drawn.revision}
  <div class="full">
    <Card title={t("settings.themeLabel")} note={t("settings.themeHint")}>
      <div class="themes" role="radiogroup" aria-label={t("settings.themeLabel")}>
        {#each THEMES as theme (theme.value)}
          <RadioCard
            name="theme"
            checked={settings.theme === theme.value}
            onselect={() => save({ theme: theme.value })}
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

      <SettingRow label={t("settings.darkVariantLabel")} hint={t("settings.darkVariantHint")}>
        {#snippet children(labelId)}
          <SegmentedControl
            labelledby={labelId}
            options={[
              { value: "dark" as DarkVariant, label: t("settings.themeDark") },
              { value: "oled" as DarkVariant, label: t("settings.themeOled") },
            ]}
            value={settings.dark_variant}
            onchange={(dark_variant) => save({ dark_variant })}
          />
        {/snippet}
      </SettingRow>

      <SettingRow
        label={t("settings.scaleLabel")}
        hint={t("settings.scaleHint", { plus: `${key} +`, minus: `${key} −` })}
      >
        {#snippet children(labelId)}
          <SegmentedControl
            labelledby={labelId}
            options={UI_SCALES.map((scale, index) => ({ value: scale as number, label: t(SCALE_LABELS[index]) }))}
            value={snapScale(settings.ui_scale)}
            onchange={(ui_scale) => save({ ui_scale })}
          />
        {/snippet}
      </SettingRow>
    </Card>
  </div>

  <Card title={t("settings.languageHeading")}>
    <SettingRow label={t("settings.languageLabel")} hint={t("settings.languageHint")}>
      {#snippet children(labelId)}
        <Select
          labelledby={labelId}
          options={[
            { value: "", label: t("settings.languageSystem", { language: LANGUAGE_NAMES[systemLanguage] }) },
            { value: "en", label: LANGUAGE_NAMES.en },
            { value: "fr", label: LANGUAGE_NAMES.fr },
          ]}
          value={settings.language ?? ""}
          onchange={(language) => save({ language: (language || null) as Language | null })}
        />
      {/snippet}
    </SettingRow>
  </Card>
{/key}

<style>
  .themes {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    margin-bottom: 8px;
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
</style>
