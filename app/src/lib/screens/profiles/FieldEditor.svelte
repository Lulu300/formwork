<!-- An open field row (05-06, 05-08): label and Markdown key, the key it reads (its own or
     another field's, `source`), place, state, kind of value and format, default value,
     the values it offers with their other names (TPL-22) and whether it holds several
     (TPL-41). -->
<script lang="ts">
  import LoadFailed from "#lib/ui/LoadFailed.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import { onDestroy } from "svelte";

  import type { ProfilePlace } from "#lib/api/templates.ts";
  import * as profilesApi from "#lib/api/profiles.ts";
  import type { Join } from "#lib/api/profile.ts";
  import { fieldLabel, t } from "#lib/i18n/current.svelte.ts";
  import {
    DATE_FORMATS,
    FREE_TEXT,
    VERSION_FORMATS,
    type ValueKind,
    choosesKind,
    formatKind,
    fromLdml,
    kindChange,
    valueKind,
  } from "#lib/profiles/formats.ts";
  import {
    type DefaultKind,
    type FieldRow,
    type FieldState,
    aliasError,
    fieldAliases,
    fieldSource,
    multipleSwitch,
    sourceChoices,
    sourceCycle,
    uniqueKey,
    yamlExample,
  } from "#lib/profiles/rows.ts";
  import { standardProperty } from "#lib/profiles/targets.ts";
  import { debounced } from "#lib/ui/debounce.ts";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import Select, { type SelectOption } from "#lib/ui/Select.svelte";
  import Switch from "#lib/ui/Switch.svelte";
  import { languageInText } from "#lib/profiles.svelte.ts";
  import IconButton from "#lib/ui/IconButton.svelte";
  import OptionList from "./OptionList.svelte";
  import PlacePicker from "./PlacePicker.svelte";
  import { dateExamples, SLUG_DELAY, today } from "./shared";

  interface Props {
    row: FieldRow;
    /** Every row of the variant, this one included: the keys it can read. */
    rows: FieldRow[];
    places: ProfilePlace[];
    /** The other keys of the variant: a key generated from the label avoids them. */
    taken: string[];
    labels: Record<string, string>;
    lang: string;
    /** The language has a Word template: without one, a field has no place to pick. */
    word: boolean;
    /** The option aliases of the field (alias → option), as the draft holds them. */
    aliases: Record<string, string> | undefined;
    onalias: (alias: string, option: string) => void;
    onunalias: (alias: string) => void;
    onremove: () => void;
  }

  let { row, rows, word, places, taken, labels, lang, aliases, onalias, onunalias, onremove }: Props = $props();

  const id = $props.id();
  /** A new field's key follows its label until the key is typed. */
  let keyTyped = $state(false);
  let customFormat = $state(false);
  let examples = $state<Record<string, string>>({});
  const CUSTOM = "custom";

  const kind = $derived(formatKind(row));
  /** A field reading `date` or `version` keeps its kind; any other may hold text, a date or a version. */
  const kindChosen = $derived(choosesKind(row));
  const shownKind = $derived<ValueKind>(valueKind(row));
  const KINDS = $derived<{ value: ValueKind; label: string }[]>([
    { value: "text", label: t("fields.kindText") },
    { value: "date", label: t("fields.kindDate") },
    { value: "version", label: t("fields.kindVersion") },
  ]);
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
          // Text is a kind of its own for a field that does not read `date`.
          ...(kindChosen ? [] : [{ value: FREE_TEXT, label: t("fields.freeText"), hint: t("fields.freeTextOption") }]),
          { value: CUSTOM, label: t("fields.customFormat") },
        ],
  );
  const STATES = $derived<{ value: FieldState; label: string }[]>([
    { value: "required", label: t("fields.required") },
    { value: "optional", label: t("fields.optional") },
    { value: "disabled", label: t("fields.disabled") },
  ]);
  const DATE_DEFAULTS = $derived<SelectOption[]>([
    { value: "conversion", label: t("fields.defaultConversion"), hint: t("fields.defaultConversionHint") },
    { value: "file", label: t("fields.defaultFile"), hint: t("fields.defaultFileHint") },
    { value: "fixed", label: t("fields.defaultFixed") },
    { value: "none", label: t("fields.defaultNone") },
  ]);
  const property = $derived(standardProperty(row));
  const source = $derived(fieldSource(row));

  // The Markdown key the field reads (`source`): its own, the key another field reads, or one typed.
  const OWN = "own";
  const OTHER = "other";
  const choices = $derived(sourceChoices(row, rows, (other) => labels[other.key] ?? other.key));
  /** "Another key…" stays chosen while its key is typed, even when it matches a field's. */
  let typing = $state(false);
  const sourceChoice = $derived.by(() => {
    if (typing || (row.source !== null && !row.source.trim())) return OTHER;
    if (row.source === null || source === row.key.trim()) return OWN;
    return choices.some((choice) => choice.key === source) ? `key:${source}` : OTHER;
  });
  const sourceOptions = $derived<SelectOption[]>([
    { value: OWN, label: t("fields.sourceOwn"), hint: row.key.trim() },
    ...choices.map((choice) => ({
      value: `key:${choice.key}`,
      label: t("fields.sourceSame", { names: choice.names.join(", ") }),
      hint: choice.key,
    })),
    { value: OTHER, label: t("fields.sourceOther") },
  ]);
  /** Why the key read cannot be saved: none typed, or fields reading each other's key. */
  const sourceProblem = $derived.by(() => {
    if (row.source !== null && !row.source.trim()) return t("fields.errorEmptySource", { key: row.key.trim() });
    const cycle = sourceCycle(rows);
    return cycle?.includes(row.key.trim()) ? t("fields.errorSourceCycle", { keys: cycle.join(" → ") }) : null;
  });

  function chooseSource(value: string) {
    const before = sourceChoice;
    typing = value === OTHER;
    if (value === OWN) row.source = null;
    // A key read from another field is a start for the one typed.
    else if (value === OTHER) row.source = before === OWN ? "" : source;
    else row.source = value.slice("key:".length);
  }

  function chooseKind(next: ValueKind) {
    Object.assign(row, kindChange(row, next));
  }

  // The other names of the values (`option_aliases`, TPL-22), each added from its own line.
  const named = $derived(fieldAliases(aliases, row));
  let aliasDrafts = $state<Record<number, string>>({});
  const aliasProblem = (at: number) => {
    const draft = aliasDrafts[at]?.trim();
    const error = draft ? aliasError(aliases, row, draft) : null;
    return error ? t(error, { alias: draft! }) : null;
  };

  function addAlias(at: number) {
    const draft = aliasDrafts[at]?.trim();
    if (!draft || aliasProblem(at)) return;
    onalias(draft, row.options[at]);
    aliasDrafts[at] = "";
  }

  const freeText = $derived(kind === "date" && row.format === FREE_TEXT);
  /** A free-text `date` shows empty in Formwork 4.0.3 and earlier (SPEC §6.2). */
  const readsDate = $derived(source === "date");
  const yaml = $derived(yamlExample(row, row.label.trim() || fieldLabel(source), today()));
  const JOINS = $derived<{ value: Join; label: string }[]>([
    { value: "line", label: t("fields.joinLine") },
    { value: "comma", label: t("fields.joinComma") },
  ]);
  const multiple = $derived(multipleSwitch(row, places));

  // The examples of the date formats, written by the engine in the variant's language.
  $effect(() => {
    if (kind !== "date") return;
    void dateExamples(dateFormats, lang).then((written) => (examples = written));
  });

  // The key follows the label once typing pauses: the engine writes the slug.
  const suggestKey = debounced(() => {
    const label = row.label;
    profilesApi.slug(label).then(
      (slug) => {
        if (!keyTyped && row.label === label) row.key = uniqueKey(slug, taken);
      },
      () => undefined, // The user types the key.
    );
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
    <label class="caption" for="{id}-source">{t("fields.source")}</label>
    <div class="select">
      <Select id="{id}-source" options={sourceOptions} value={sourceChoice} onchange={chooseSource} />
    </div>
    {#if sourceChoice === OTHER}
      <input
        class="mono"
        type="text"
        aria-label={t("fields.sourceKey")}
        value={row.source ?? ""}
        oninput={(event) => (row.source = event.currentTarget.value)}
      />
    {/if}
    {#if sourceProblem}
      <p class="hint error" role="alert">{sourceProblem}</p>
    {:else if source !== row.key.trim()}
      <p class="hint">{t("fields.sourceHint", { key: source })}</p>
    {/if}
    <p class="hint">{t("fields.yamlHint")} <code>{yaml}</code></p>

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

    {#if kindChosen}
      <span class="caption" id="{id}-kind">{t("fields.kind")}</span>
      <SegmentedControl options={KINDS} value={shownKind} onchange={chooseKind} labelledby="{id}-kind" />
    {/if}
    {#if kind && shownKind !== "text"}
      <label class="caption" for="{id}-format">
        {t(kind === "version" && !kindChosen ? "fields.versionFormat" : "fields.format")}
      </label>
      <div class="select">
        <Select id="{id}-format" options={formatOptions} value={row.format} onchange={chooseFormat} />
      </div>
      <p class="hint">
        {kind === "version"
          ? t(kindChosen ? "fields.kindVersionHint" : "fields.versionHint")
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

    <label class="caption" for="{id}-options">{t("fields.options")}</label>
    <p class="hint">{t("fields.optionsHint")}</p>
    <OptionList id="{id}-options" bind:values={row.options} />

    {#if word && row.options.length > 0}
      <span class="caption" id="{id}-aliases">{t("fields.aliases")}</span>
      <p class="hint">{t("fields.aliasesHint")}</p>
      <ul class="aliases" aria-labelledby="{id}-aliases">
        {#each row.options as option, at (at)}
          {@const problem = aliasProblem(at)}
          <li>
            <span class="option">{option}</span>
            {#each named.byOption[at] ?? [] as alias (alias)}
              <span class="alias">
                {alias}
                <IconButton icon="close" size="small" label={t("tags.remove", { value: alias })} onclick={() => onunalias(alias)} />
              </span>
            {/each}
            <span class="add">
              <input
                type="text"
                aria-label={t("fields.aliasFor", { value: option })}
                aria-invalid={problem !== null}
                placeholder={t("fields.aliasPlaceholder")}
                bind:value={aliasDrafts[at]}
                onkeydown={(event) => {
                  if (event.key !== "Enter") return;
                  event.preventDefault();
                  addAlias(at);
                }}
              />
              <IconButton
                icon="plus"
                size="small"
                label={t("fields.aliasAdd", { value: option })}
                disabled={!aliasDrafts[at]?.trim() || problem !== null}
                onclick={() => addAlias(at)}
              />
            </span>
            {#if problem}<p class="hint error" role="alert">{problem}</p>{/if}
          </li>
        {/each}
        {#if named.strays.length > 0}
          <li>
            <span class="option muted">{t("fields.aliasStrays")}</span>
            {#each named.strays as alias (alias)}
              <span class="alias">
                {alias}
                <IconButton icon="close" size="small" label={t("tags.remove", { value: alias })} onclick={() => onunalias(alias)} />
              </span>
            {/each}
          </li>
        {/if}
      </ul>
    {/if}

    <Switch bind:checked={row.multiple} disabled={multiple.disabled} hint={t(multiple.hint, { key: source })}>
      {t("fields.multiple")}
    </Switch>
    {#if row.multiple}
      <span class="caption" id="{id}-join">{t("fields.join")}</span>
      <SegmentedControl options={JOINS} bind:value={row.join} labelledby="{id}-join" />
      {#if row.join === "comma"}
        <p class="hint">{t("fields.joinCommaHint")}</p>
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
  {#await import("./DateFormatDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: DateFormatDialog }}
    <DateFormatDialog
      format={row.format === FREE_TEXT ? "" : row.format}
      {lang}
      field={row.label.trim() || fieldLabel(row.key)}
      onuse={(format) => (row.format = format)}
      onclose={() => (customFormat = false)}
    />
  {:catch}
    <LoadFailed />
  {/await}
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

  .hint.error {
    color: var(--warn);
  }

  /* Each value with its other names as chips, then a line to add one. */
  .aliases {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .aliases li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 6px;
  }

  .aliases .option {
    min-width: 0;
    color: var(--head);
    font-size: 12.5px;
    font-weight: 600;
  }

  .aliases .option.muted {
    color: var(--muted);
    font-weight: 400;
  }

  .alias {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    padding: 0 0 0 8px;
    border-radius: 999px;
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--head);
    font-size: 12px;
  }

  .alias :global(.icon-button) {
    width: 22px;
    height: 22px;
    border: 0;
    background: none;
  }

  .aliases .add {
    display: flex;
    flex: 1 1 140px;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }

  .aliases .add input {
    flex: 1;
    min-width: 0;
  }

  .aliases .hint {
    flex-basis: 100%;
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
