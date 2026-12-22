<!-- 04 Output, options of this conversion (WP-187a): what the CLI and the MCP server can
     switch for one conversion, closed by default. The PDF engine, layout and typography
     off, formulas and Mermaid diagrams (the profile's choice, on or off), and the name or
     path of the output. Each row says what applies while it is left alone; the closed
     area counts what is set. The Markdown options only show for a Markdown input, since a
     Word input ignores them (PDF-10). -->
<script lang="ts">
  import { ENGINE_NAMES, type ConversionChoices, type Switch, choicesSet } from "$lib/convert";
  import type { PdfChoice } from "$lib/api/convert";
  import { t } from "$lib/i18n/current.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";
  import Select, { type SelectOption } from "$lib/ui/Select.svelte";

  interface Props {
    choices: ConversionChoices;
    /** The area is open; closed by default. */
    open?: boolean;
    /** The input is Markdown: the Markdown options show. */
    markdown: boolean;
    /** The conversion writes a PDF: the engine shows. */
    pdf: boolean;
    /** The engines offered, `auto` first. */
    engines: PdfChoice[];
    /** What applies while the engine is left alone, as a name, e.g. "LibreOffice". */
    engineDefault: string;
    /** What applies when left alone: the profile's layout and typography, and the document's or the profile's formulas and diagrams. */
    profile: {
      layoutOff: boolean;
      typographyOff: boolean;
      math: { on: boolean; fromDocument: boolean };
      mermaid: { on: boolean; fromDocument: boolean };
    };
    /** The extensions that fit when the output name has another one, else `null`. */
    wrongName: string[] | null;
    disabled: boolean;
    /** The user chose another engine. */
    onengine: (engine: PdfChoice | null) => void;
  }

  let { choices = $bindable(), open = $bindable(false), markdown, pdf, engines, engineDefault, profile, wrongName, disabled, onengine }: Props = $props();

  const DEFAULT = "default";
  const bodyId = $props.id();
  const count = $derived(choicesSet(choices));

  const engineName = (engine: PdfChoice) =>
    engine === "auto" ? t("options.engineAuto") : engine === "theme" ? t("options.engineTheme") : ENGINE_NAMES[engine];
  const ENGINES = $derived<SelectOption[]>([
    { value: DEFAULT, label: t("options.engineDefault", { engine: engineDefault }) },
    ...engines.map((engine) => ({ value: engine, label: engineName(engine) })),
  ]);

  const stateName = (on: boolean) => t(on ? "options.on" : "options.off").toLowerCase();
  /** The profile's value as the label of "default", then the two choices. */
  const switches = (alone: { on: boolean; fromDocument: boolean }) => [
    { value: "default", label: t(alone.fromDocument ? "options.document" : "options.profile", { state: stateName(alone.on) }) },
    { value: "on", label: t("options.on") },
    { value: "off", label: t("options.off") },
  ];
  const skips = (profileOff: boolean) => [
    { value: DEFAULT, label: t("options.profile", { state: stateName(!profileOff) }) },
    { value: "off", label: t("options.off") },
  ];
</script>

<div class="options">
  <button type="button" class="head" aria-expanded={open} aria-controls={bodyId} onclick={() => (open = !open)}>
    <span class="chevron" class:turned={open}><Icon name="chevron-right" size={14} /></span>
    <span class="title">{t("options.heading")}</span>
    {#if count > 0}<span class="count">{t("options.set", { count })}</span>{/if}
  </button>

  {#if open}
    <div class="body" id={bodyId}>
      {#if pdf}
        <div class="row">
          <div class="about">
            <span class="name">{t("options.engine")}</span>
            <span class="hint">{t("options.engineHint")}</span>
          </div>
          <div class="control select">
            <Select
              options={ENGINES}
              value={choices.engine ?? DEFAULT}
              labelledby="options-engine"
              {disabled}
              onchange={(next) => onengine(next === DEFAULT ? null : (next as PdfChoice))}
            />
            <span class="sr-only" id="options-engine">{t("options.engine")}</span>
          </div>
        </div>
      {/if}

      {#if markdown}
        <div class="row">
          <div class="about">
            <span class="name">{t("options.layout")}</span>
            <span class="hint">{t("options.layoutHint")}</span>
          </div>
          <div class="control">
            <SegmentedControl
              options={skips(profile.layoutOff)}
              value={choices.layoutOff ? "off" : DEFAULT}
              label={t("options.layout")}
              onchange={(next) => (choices.layoutOff = next === "off")}
            />
          </div>
        </div>
        <div class="row">
          <div class="about">
            <span class="name">{t("options.typography")}</span>
            <span class="hint">{t("options.typographyHint")}</span>
          </div>
          <div class="control">
            <SegmentedControl
              options={skips(profile.typographyOff)}
              value={choices.typographyOff ? "off" : DEFAULT}
              label={t("options.typography")}
              onchange={(next) => (choices.typographyOff = next === "off")}
            />
          </div>
        </div>
        <div class="row">
          <div class="about">
            <span class="name">{t("options.math")}</span>
            <span class="hint">{t("options.mathHint")}</span>
          </div>
          <div class="control">
            <SegmentedControl
              options={switches(profile.math)}
              value={choices.math}
              label={t("options.math")}
              onchange={(next) => (choices.math = next as Switch)}
            />
          </div>
        </div>
        <div class="row">
          <div class="about">
            <span class="name">{t("options.mermaid")}</span>
            <span class="hint">{t("options.mermaidHint")}</span>
          </div>
          <div class="control">
            <SegmentedControl
              options={switches(profile.mermaid)}
              value={choices.mermaid}
              label={t("options.mermaid")}
              onchange={(next) => (choices.mermaid = next as Switch)}
            />
          </div>
        </div>
      {/if}

      <div class="row">
        <div class="about">
          <label class="name" for="options-output">{t("options.output")}</label>
          <span class="hint">{t("options.outputHint")}</span>
        </div>
        <div class="control text">
          <input id="options-output" type="text" class="mono" {disabled} placeholder={t("options.outputPlaceholder")} bind:value={choices.output} aria-invalid={wrongName !== null} />
        </div>
        {#if wrongName}
          <p class="problem" role="alert">{t("options.outputExtension", { extensions: wrongName.map((extension) => `.${extension}`).join(", ") })}</p>
        {/if}
      </div>
    </div>
  {/if}
</div>

<style>
  .options {
    display: flex;
    flex-direction: column;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 0;
    border: 0;
    background: none;
    color: var(--head);
    font: inherit;
    font-size: 13px;
    font-weight: 600;
    text-align: left;
    cursor: pointer;
  }

  .chevron {
    display: inline-flex;
    color: var(--muted);
    transition: transform 0.15s;
  }

  .chevron.turned {
    transform: rotate(90deg);
  }

  .count {
    margin-left: auto;
    color: var(--muted);
    font-size: 12px;
    font-weight: 400;
  }

  .body {
    display: flex;
    flex-direction: column;
    margin-top: 4px;
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 1px var(--line-in);
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 14px;
    padding: 10px 12px;
  }

  .row + .row {
    border-top: 1px solid var(--rule);
  }

  .about {
    display: flex;
    flex: 1 1 11rem;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .name {
    color: var(--head);
    font-size: 13px;
  }

  .hint {
    color: var(--muted);
    font-size: 11.5px;
  }

  .control {
    flex: none;
    max-width: 100%;
  }

  .control.select,
  .control.text {
    width: clamp(150px, 45%, 230px);
  }

  .control.text input {
    width: 100%;
  }

  .problem {
    flex-basis: 100%;
    margin: 0;
    color: var(--err);
    font-size: 11.5px;
  }

  .mono {
    font-family: var(--font-mono);
    font-size: 11.5px;
  }
</style>
