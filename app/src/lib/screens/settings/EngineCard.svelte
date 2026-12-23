<!-- Settings › Advanced › PDF engine: Automatic, Word, LibreOffice or ONLYOFFICE, each with
     the state found on this computer and its version (for ONLYOFFICE, the suite found). The engines are looked up when the section is
     first shown and again on "Redetect", which shows the time of the last look-up. With no
     engine found, it shows the engines' install help (`pdf.no-engine`); a failed look-up
     says so, without guessing. -->
<script lang="ts">
  import { untrack } from "svelte";

  import type { PdfEngine } from "#lib/api/convert.ts";
  import type { PdfEngines } from "#lib/api/settings.ts";
  import { ENGINE_NAMES } from "#lib/convert.ts";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { pdfEngines } from "#lib/probes.ts";
  import { appSettings } from "#lib/settings.svelte.ts";
  import Badge from "#lib/ui/Badge.svelte";
  import Banner from "#lib/ui/Banner.svelte";
  import Button from "#lib/ui/Button.svelte";
  import Card from "#lib/ui/Card.svelte";
  import RadioRow from "./RadioRow.svelte";
  import { drawn, save } from "./save.svelte";

  interface Props {
    /** The section is shown: the engines are looked up the first time. */
    active: boolean;
  }

  let { active }: Props = $props();

  const ENGINES: { id: PdfEngine; hint: MessageKey }[] = [
    { id: "word", hint: "settings.engineWordHint" },
    { id: "libreoffice", hint: "settings.engineLibreOfficeHint" },
    { id: "onlyoffice", hint: "settings.engineOnlyOfficeHint" },
  ];

  /** The engines found; `null` while looking, `"failed"` when the look-up failed. */
  let detected = $state<PdfEngines | "failed" | null>(null);
  const found = $derived(detected === null || detected === "failed" ? null : detected.found);
  let checkedAt = $state<Date | null>(null);

  const settings = $derived(appSettings.settings);
  const time = $derived(
    checkedAt?.toLocaleTimeString(document.documentElement.lang || undefined, {
      hour: "2-digit",
      minute: "2-digit",
    }),
  );

  $effect(() => {
    if (active && !checkedAt) untrack(() => void detect());
  });

  /** Looks the engines up again (`again`), or takes the last look-up of this session. */
  async function detect(again = false) {
    detected = null;
    if (again) pdfEngines.reset();
    const looked = await pdfEngines().catch(() => null);
    detected = looked?.engines ?? "failed";
    checkedAt = looked?.at ?? new Date();
  }

  function engineState(engine: PdfEngine): string {
    if (detected === "failed") return t("settings.engineUnknown");
    if (found === null) return t("settings.engineLooking");
    const match = found.find((item) => item.engine === engine);
    if (!match) return t("settings.engineMissing");
    return match.version ? t("settings.engineFoundVersion", { version: match.version }) : t("settings.engineFound");
  }
</script>

<Card title={t("settings.engineHeading")} note={t("settings.engineNote")}>
  {#snippet actions()}
    {#if time}<span class="checked">{t("settings.engineChecked", { time })}</span>{/if}
    <Button size="small" disabled={detected === null} onclick={() => detect(true)}>
      <svg width="13" height="13" viewBox="0 0 13 13" aria-hidden="true">
        <path d="M11 6.5A4.5 4.5 0 1 1 9.7 3.3M11 1.8v2.6H8.4" />
      </svg>
      {t("settings.engineRedetect")}
    </Button>
  {/snippet}
  {#if detected === "failed"}
    <div class="notice"><Banner>{t("settings.engineFailed")}</Banner></div>
  {:else if detected?.install_help}
    <div class="notice"><Banner tone="warn">{detected.install_help}</Banner></div>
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
        {@const present = found?.some((item) => item.engine === engine.id) ?? detected === "failed"}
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
        {@const warning = found?.find((item) => item.engine === engine.id)?.warning}
        {#if warning}<div class="notice"><Banner tone="warn">{warning}</Banner></div>{/if}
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

  .notice {
    margin-bottom: 10px;
    user-select: text;
    -webkit-user-select: text;
  }

  .engines {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
</style>
