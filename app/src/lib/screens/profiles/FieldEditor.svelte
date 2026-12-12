<!-- An open field row (05-06, 05-08): label and Markdown key, place, state, format, default
     value (D8) and allowed values. -->
<script lang="ts">
  import { onDestroy } from "svelte";

  import * as api from "$lib/api";
  import { fieldLabel, t } from "$lib/i18n/current.svelte";
  import {
    DATE_FORMATS,
    type DefaultKind,
    FREE_TEXT,
    type FieldRow,
    type FieldState,
    VERSION_FORMATS,
    formatKind,
    fromLdml,
    linkBlock,
    standardProperty,
    targetKind,
    targetName,
    uniqueKey,
  } from "$lib/profiles";
  import { debounced } from "$lib/ui/debounce";
  import Switch from "$lib/ui/Switch.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";
  import Select, { type SelectOption } from "$lib/ui/Select.svelte";
  import TagInput from "$lib/ui/TagInput.svelte";
  import { languageInText } from "$lib/profiles.svelte";
  import DateFormatDialog from "./DateFormatDialog.svelte";
  import PlacePicker from "./PlacePicker.svelte";
  import { dateExamples, SLUG_DELAY, today } from "./shared";

  interface Props {
    row: FieldRow;
    /** Every row of the variant: a link needs a content control that shows the same value. */
    rows: FieldRow[];
    /** The row's property is linked to its content controls (`linked_properties`, TPL-40). */
    linked: boolean;
    onlink: (on: boolean) => void;
    places: api.ProfilePlace[];
    /** The other keys of the variant: a key generated from the label avoids them. */
    taken: string[];
    labels: Record<string, string>;
    lang: string;
    /** The language has a Word template: without one, a field has no place to pick. */
    word: boolean;
    onremove: () => void;
  }

  let { row, rows, linked, onlink, word, places, taken, labels, lang, onremove }: Props = $props();

  const id = $props.id();
  /** A new field's key follows its label until the key is typed (D7). */
  let keyTyped = $state(false);
  let customFormat = $state(false);
  let examples = $state<Record<string, string>>({});
  const CUSTOM = "custom";

  const kind = $derived(formatKind(row));
  const dateFormats = $derived(
    DATE_FORMATS.includes(row.format) || !row.format || row.format === FREE_TEXT
      ? DATE_FORMATS
      : [...DATE_FORMATS, row.format],
  );
  const formatOptions = $derived<SelectOption[]>(
    kind === "version"
      ? VERSION_FORMATS.map((version) => ({ value: version.format, label: version.first, hint: version.format }))
      : [
          ...dateFormats.map((format) => ({
            value: format,
            label: examples[format] ?? format,
            hint: fromLdml(format),
          })),
          { value: FREE_TEXT, label: t("fields.freeText"), hint: t("fields.freeTextOption") },
          { value: CUSTOM, label: t("fields.customFormat") },
        ],
  );
  const STATES = $derived<{ value: FieldState; label: string }[]>([
    { value: "required", label: t("fields.required") },
    { value: "optional", label: t("fields.optional") },
    { value: "disabled", label: t("fields.disabled") },
  ]);
  const DATE_DEFAULTS = $derived<SelectOption[]>([
    { value: "conversion", label: t("fields.defaultConversion") },
    { value: "file", label: t("fields.defaultFile"), hint: t("fields.defaultFileHint") },
    { value: "fixed", label: t("fields.defaultFixed") },
    { value: "none", label: t("fields.defaultNone") },
  ]);
  const property = $derived(standardProperty(row));
  const block = $derived(targetKind(row.target) === "prop" ? linkBlock(row, rows) : null);
  const blockText = $derived(
    block === "custom"
      ? t("fields.linkCustom", { name: targetName(row.target) })
      : block === "disabled"
        ? t("fields.linkDisabled")
        : t("fields.linkNoControl", { key: row.base.source ?? row.key }),
  );
  /** Another field reads the same Markdown key: the form shows it once (SPEC §6.1, property fields). */
  const twin = $derived(row.base.source !== undefined && row.base.source !== row.key ? row.base.source : null);
  const freeText = $derived(kind === "date" && row.format === FREE_TEXT);
  /** A free-text `date` shows empty in Formwork 4.0.3 and earlier (SPEC §6.2). */
  const readsDate = $derived((row.base.source ?? row.key) === "date");
  const yaml = $derived(
    kind === "date" && !freeText
      ? `${row.key}: ${today()}`
      : kind === "version"
        ? `${row.key}: "1.2"`
        : `${row.key}: ${row.label.trim() || fieldLabel(row.key)}`,
  );

  // The examples of the date formats, written by the engine in the variant's language.
  $effect(() => {
    if (kind !== "date") return;
    void dateExamples(dateFormats, lang).then((written) => (examples = written));
  });

  // The key follows the label once typing pauses: the engine writes the slug.
  const suggestKey = debounced(async () => {
    const label = row.label;
    const key = uniqueKey(await api.slug(label), taken);
    if (!keyTyped && row.label === label) row.key = key;
  }, SLUG_DELAY);
  onDestroy(suggestKey.cancel);

  function labelTyped() {
    if (row.origKey === null && !keyTyped) suggestKey();
  }

  function chooseFormat(format: string) {
    if (format === CUSTOM) customFormat = true;
    else row.format = format;
    // A free-text value is not a date: a date default would show ISO as written.
    if (format === FREE_TEXT && row.defaultKind !== "fixed") row.defaultKind = "none";
  }
</script>

<div class="editor">
  <div class="column">
    <div class="pair">
      <div class="field">
        <label for="{id}-label">{t("fields.label")}</label>
        <input
          id="{id}-label"
          type="text"
          placeholder={fieldLabel(row.key)}
          bind:value={row.label}
          oninput={labelTyped}
        />
      </div>
      <div class="field">
        <label for="{id}-key">{t("fields.key")}</label>
        <input id="{id}-key" class="mono" type="text" bind:value={row.key} oninput={() => (keyTyped = true)} />
      </div>
    </div>
    <p class="hint">{t("fields.yamlHint")} <code>{yaml}</code></p>
    {#if twin}<p class="hint">{t("fields.twinHint", { key: twin })}</p>{/if}

    {#if word}
      <span class="caption" id="{id}-place">{t("fields.place")}</span>
      <div class="place" role="group" aria-labelledby="{id}-place">
        <PlacePicker {places} target={row.target} self={row.key} {labels} {lang} onchange={(target) => (row.target = target)} />
      </div>
    {/if}
  </div>

  <div class="column">
    <span class="caption" id="{id}-state">{t("fields.state")}</span>
    <SegmentedControl options={STATES} bind:value={row.state} labelledby="{id}-state" />

    {#if kind}
      <label class="caption" for="{id}-format">
        {t(kind === "version" ? "fields.versionFormat" : "fields.format")}
      </label>
      <div class="select">
        <Select id="{id}-format" options={formatOptions} value={row.format} onchange={chooseFormat} />
      </div>
      <p class="hint">
        {kind === "version"
          ? t("fields.versionHint")
          : freeText
            ? t("fields.freeTextHint")
            : t("fields.monthsHint", { language: languageInText(lang) })}
      </p>
      {#if freeText && readsDate}
        <p class="hint">{t("fields.freeTextOlder")}</p>
      {/if}
    {/if}

    <span class="caption" id="{id}-value">{t("fields.value")}</span>
    <p class="hint">{t("fields.valueHint")}</p>
    {#if kind === "date" && !freeText}
      <div class="select">
        <Select
          options={DATE_DEFAULTS}
          value={row.defaultKind}
          labelledby="{id}-value"
          onchange={(value) => (row.defaultKind = value as DefaultKind)}
        />
      </div>
    {/if}
    {#if kind !== "date" || freeText || row.defaultKind === "fixed"}
      <input
        type="text"
        aria-labelledby="{id}-value"
        placeholder={t("fields.defaultPlaceholder")}
        bind:value={row.defaultValue}
        oninput={() => {
          if (kind !== "date" || freeText) row.defaultKind = row.defaultValue.trim() ? "fixed" : "none";
        }}
      />
    {/if}

    {#if targetKind(row.target) === "choice"}
      <label class="caption" for="{id}-options">{t("fields.options")}</label>
      <TagInput id="{id}-options" bind:values={row.options} placeholder={t("fields.optionsPlaceholder")} />
    {/if}

    {#if targetKind(row.target) === "prop"}
      <span class="caption">{t("fields.link")}</span>
      {#if block !== null}
        <p class="hint">{blockText}</p>
      {/if}
      {#if block === null || linked}
        <Switch checked={linked} onchange={onlink} hint={t("fields.linkHint")}>
          {t("fields.linkSwitch", { name: targetName(row.target) })}
        </Switch>
      {/if}
    {/if}

    {#if property}
      <p class="hint">{t("fields.keepProperty")}</p>
    {:else}
      <button type="button" class="remove" onclick={onremove}>{t("fields.remove")}</button>
    {/if}
  </div>
</div>

{#if customFormat}
  <DateFormatDialog
    format={row.format === FREE_TEXT ? "" : row.format}
    {lang}
    field={row.label.trim() || fieldLabel(row.key)}
    onuse={(format) => (row.format = format)}
    onclose={() => (customFormat = false)}
  />
{/if}

<style>
  .editor {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 0.85fr);
    gap: 14px 22px;
    padding: 12px 12px 16px;
  }

  .column {
    display: flex;
    flex-direction: column;
    gap: 7px;
    min-width: 0;
  }

  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  label,
  .caption {
    margin-top: 4px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .hint {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  .hint code {
    color: var(--head);
  }

  .place {
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  .select {
    max-width: 260px;
  }

  .remove {
    align-self: flex-start;
    margin-top: 8px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--warn);
    font-size: 12.5px;
    text-decoration: underline;
    cursor: pointer;
  }

  @media (max-width: 1099.98px) {
    .editor,
    .pair {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
