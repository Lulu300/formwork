<!-- Settings › Advanced › PDF engine: Automatic, Word or LibreOffice, each with the state
     found on this computer and its version. The engines are looked up when the section is
     first shown and again on "Redetect", which shows the time of the last look-up. With no
     engine found, it says how to install LibreOffice, as the `pdf.no-engine` error does. -->
<script lang="ts">
  import { untrack } from "svelte";

  import * as api from "$lib/api";
  import { ENGINE_NAMES } from "$lib/convert";
  import type { MessageKey } from "$lib/i18n";
  import { t } from "$lib/i18n/current.svelte";
  import { appSettings } from "$lib/settings.svelte";
  import Badge from "$lib/ui/Badge.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import RadioRow from "./RadioRow.svelte";
  import { drawn, save } from "./save.svelte";
  import { libreofficeInstallCommand } from "./sections";

  interface Props {
    /** The section is shown: the engines are looked up the first time. */
    active: boolean;
  }

  let { active }: Props = $props();

  const ENGINES: { id: api.PdfEngine; hint: MessageKey }[] = [
    { id: "word", hint: "settings.engineWordHint" },
    { id: "libreoffice", hint: "settings.engineLibreOfficeHint" },
  ];

  /** The engines found; `null` while looking. */
  let found = $state<api.FoundEngine[] | null>(null);
  let checkedAt = $state<Date | null>(null);

  const settings = $derived(appSettings.settings);
  const time = $derived(
    checkedAt?.toLocaleTimeString(document.documentElement.lang || undefined, {
      hour: "2-digit",
      minute: "2-digit",
    }),
  );

  $effect(() => {
    if (active && !checkedAt) untrack(detect);
  });

  async function detect() {
    found = null;
    found = await api.detectPdfEngines().catch(() => []);
    checkedAt = new Date();
  }

  function engineState(engine: api.PdfEngine): string {
    if (found === null) return t("settings.engineLooking");
    const match = found.find((item) => item.engine === engine);
    if (!match) return t("settings.engineMissing");
    return match.version ? t("settings.engineFoundVersion", { version: match.version }) : t("settings.engineFound");
  }
</script>

<Card title={t("settings.engineHeading")} note={t("settings.engineNote")}>
  {#snippet actions()}
    {#if time}<span class="checked">{t("settings.engineChecked", { time })}</span>{/if}
    <Button size="small" disabled={found === null} onclick={detect}>
      <svg width="13" height="13" viewBox="0 0 13 13" aria-hidden="true">
        <path d="M11 6.5A4.5 4.5 0 1 1 9.7 3.3M11 1.8v2.6H8.4" />
      </svg>
      {t("settings.engineRedetect")}
    </Button>
  {/snippet}
  {#if found?.length === 0}
    <div class="none">
      <Banner tone="warn">
        {t("settings.engineNone")}
        <code>{libreofficeInstallCommand(navigator.userAgent)}</code>
      </Banner>
    </div>
  {/if}
  {#key drawn.revision}
    <div class="engines" role="radiogroup" aria-label={t("settings.engineHeading")}>
      <RadioRow
        name="pdf-engine"
        checked={settings.pdf_engine === null}
        onselect={() => save({ pdf_engine: null })}
        label={t("settings.engineAuto")}
        hint={t("settings.engineHelp")}
      />
      {#each ENGINES as engine (engine.id)}
        {@const present = found?.some((item) => item.engine === engine.id) ?? false}
        <RadioRow
          name="pdf-engine"
          checked={settings.pdf_engine === engine.id}
          disabled={!present && settings.pdf_engine !== engine.id}
          onselect={() => save({ pdf_engine: engine.id })}
          label={ENGINE_NAMES[engine.id]}
          hint={t(engine.hint)}
        >
          <Badge tone={found === null ? "neutral" : present ? "jade" : "warn"}>{engineState(engine.id)}</Badge>
        </RadioRow>
      {/each}
    </div>
  {/key}
</Card>

<style>
  .checked {
    align-self: center;
    color: var(--muted);
    font-size: 11.5px;
  }

  path {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .none {
    margin-bottom: 10px;
  }

  code {
    display: block;
    margin-top: 6px;
    font-family: var(--font-mono);
    font-size: 12px;
    user-select: text;
    -webkit-user-select: text;
  }

  .engines {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
</style>
