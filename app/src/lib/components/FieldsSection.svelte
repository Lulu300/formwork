<!-- 03 Document fields (Markdown input): the fields of the profile variant under their
     labels, prefilled from the front matter or else the profile default (marked "default"
     until edited), each with the widget that fits: a list, a multiple choice, one value per
     line, or a calendar beside a date. Above them, how many are filled; below, the box that
     saves the values to the Markdown file. The title and subtitle take the full width; the
     other fields go in columns, one when the card is narrow. The document property fields
     (4.10) are in a group of their own, closed until the document or a missing field needs it.
     Last, the Document group: the version history with "New version…" and the
     button that opens the whole history, then the front matter keys that no field fills:
     the authors, one per line (FMT-06), the table of contents and the language, shown only. -->
<script lang="ts">
  import type { FormField, HistoryEntry } from "#lib/api/documents.ts";
  import { fileName } from "../convert";
  import { filledCount, isDefaultShown, shownValue, valueLines } from "../form-values";
  import { type DocumentKeys, newestEntry } from "#lib/document-tools.ts";
  import { dateFormatOf } from "#lib/form-dates.ts";
  import { t, uiLanguage } from "#lib/i18n/current.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import IconButton from "#lib/ui/IconButton.svelte";
  import MultiSelect from "#lib/ui/MultiSelect.svelte";
  import Select from "#lib/ui/Select.svelte";
  import DateField from "./DateField.svelte";

  interface Props {
    /** The Markdown file the values come from. */
    input: string;
    fields: FormField[];
    /** The fields that write a document property, shown in their own group. */
    properties?: FormField[];
    /** The label of each field, by key. */
    labels: Record<string, string>;
    /** The fields that copy another field, by key: each shows the value of the field it names, read-only. */
    copies?: Record<string, string>;
    /** Field values by key, as the user sees them. */
    values: Record<string, string>;
    /** Keys of the required fields still empty. */
    missing: string[];
    writeBack: boolean;
    /** The language of the profile variant, for the day and month names of a calendar. */
    lang?: string;
    /** The front matter keys outside the profile fields; absent: no Document group. */
    keys?: DocumentKeys;
    /** The authors are set here: no field of the form fills them. */
    withAuthor?: boolean;
    /** The document sets `toc`: the choice offers no "not set", which would keep it anyway. */
    tocSet?: boolean;
    /** The front matter `lang`; `null` when it has none. */
    documentLang?: string | null;
    /** The document's `history`. */
    history?: HistoryEntry[];
    /** The version tools cannot run now (a conversion runs). */
    toolsDisabled?: boolean;
    /** Opens "New version". */
    onnewversion?: () => void;
    /** Opens the history editor. */
    onhistory?: () => void;
  }

  let {
    input,
    fields,
    properties = [],
    copies = {},
    labels,
    values = $bindable(),
    missing,
    writeBack = $bindable(),
    lang = "",
    keys = $bindable(),
    withAuthor = false,
    tocSet = false,
    documentLang = null,
    history = [],
    toolsDisabled = false,
    onnewversion,
    onhistory,
  }: Props = $props();

  const id = (key: string) => `field-${key}`;
  /** The card's width in CSS pixels: below 600, columns would wrap long labels on several lines. */
  let width = $state(0);
  /** Fields shown alone on their line, the title larger. */
  const WIDE = ["title", "subtitle"];
  const wide = $derived(fields.filter((field) => WIDE.includes(field.key)));
  const rest = $derived(fields.filter((field) => !WIDE.includes(field.key)));
  const everything = $derived([...fields, ...properties]);
  const typed = $derived(everything.filter((field) => !(field.key in copies)));
  const filled = $derived(filledCount(typed, values));
  /** The group is open when asked, and while a required property field is empty. */
  let open = $state(false);
  const shown = $derived(open || properties.some((field) => missing.includes(field.key)));
  /** The labels of the property fields that copy each field, by the key of the field they copy. */
  const alsoFills = $derived.by(() => {
    const byKey: Record<string, string[]> = {};
    for (const field of properties) {
      const source = copies[field.key];
      if (source) (byKey[source] ??= []).push(labels[field.key]);
    }
    return byKey;
  });
  const groupFilled = $derived(filledCount(properties.filter((field) => !(field.key in copies)), values));
  const newest = $derived(newestEntry(history));

  /**
   * The choices of a single-choice list: the options, and the value shown when it is none of
   * them. Without a default, an empty choice leaves the field to the template.
   */
  function choices(field: FormField, value: string) {
    const listed = [...field.options, ...(value && !field.options.includes(value) ? [value] : [])];
    return [...(field.default ? [] : [{ value: "", label: "—" }]), ...listed.map((option) => ({ value: option, label: option }))];
  }
</script>

{#snippet copy(field: FormField, source: string)}
  {@const value = values[source] || shownValue(field)}
  <div class="cell">
    <label class="label" for={id(field.key)}>{labels[field.key]}</label>
    <!-- The box follows the source field: a copy keeps the values of a multi-value source on their lines. -->
    {#if everything.find((other) => other.key === source)?.multiple}
      <textarea id={id(field.key)} rows="3" readonly aria-describedby={`${id(field.key)}-copy`} {value}></textarea>
    {:else}
      <input id={id(field.key)} type="text" readonly aria-describedby={`${id(field.key)}-copy`} {value} />
    {/if}
    <p class="note" id={`${id(field.key)}-copy`}>{t("form.copiesField", { field: labels[source] ?? source })}</p>
  </div>
{/snippet}

{#snippet cell(field: FormField)}
  {@const date = dateFormatOf(field)}
  {#if field.key in copies}
    {@render copy(field, copies[field.key])}
  {:else}
  <div class="cell">
    <label class="label" for={id(field.key)}>
      {labels[field.key]}
      {#if field.required}<span class="required">· {t("form.required")}</span>{/if}
      {#if isDefaultShown(field, values[field.key])}<span class="default">· {t("form.default")}</span>{/if}
    </label>
    {#if field.options.length > 0 && field.multiple}
      <MultiSelect
        id={id(field.key)}
        options={field.options}
        values={valueLines(values[field.key] ?? "")}
        onchange={(chosen) => (values[field.key] = chosen.join("\n"))}
      />
    {:else if field.options.length > 0}
      <Select
        id={id(field.key)}
        options={choices(field, values[field.key] ?? "")}
        value={values[field.key] ?? ""}
        onchange={(value) => (values[field.key] = value)}
      />
    {:else if field.multiple}
      <textarea
        id={id(field.key)}
        rows="3"
        bind:value={values[field.key]}
        placeholder={t("form.onePerLine")}
        required={field.required && !field.default}
        aria-invalid={missing.includes(field.key)}
      ></textarea>
    {:else if date}
      <DateField
        id={id(field.key)}
        {field}
        format={date}
        bind:value={values[field.key]}
        lang={lang || uiLanguage()}
        invalid={missing.includes(field.key)}
      />
    {:else}
      <input
        id={id(field.key)}
        type="text"
        class:title={field.key === "title"}
        bind:value={values[field.key]}
        required={field.required && !field.default}
        aria-invalid={missing.includes(field.key)}
      />
    {/if}
    {#if alsoFills[field.key]}
      <p class="note">{t("form.alsoFills", { fields: alsoFills[field.key].join(", ") })}</p>
    {/if}
  </div>
  {/if}
{/snippet}

<section class="fields" class:narrow={width > 0 && width < 600} bind:clientWidth={width} aria-labelledby="fields-title">
  <header>
    <h2 id="fields-title" class="step-title"><span class="step">03</span>{t("form.heading")}</h2>
    {#if everything.length > 0}
      <span class="source">
        {t("work.takenFrom")} <span class="mono">{fileName(input)}</span> · {t("work.filled", {
          filled,
          count: everything.length,
        })}
      </span>
    {/if}
  </header>
  <div class="content">
    {#if everything.length === 0}
      <p class="muted">{t("form.empty")}</p>
    {:else}
      {#each wide as field (field.key)}{@render cell(field)}{/each}
      {#if rest.length > 0}
        <div class="grid">
          {#each rest as field (field.key)}{@render cell(field)}{/each}
        </div>
      {/if}
      {#if properties.length > 0}
        <div class="group">
          <button type="button" class="group-head" aria-expanded={shown} aria-controls="properties-grid" onclick={() => (open = !shown)}>
            <span class="chevron" class:turned={shown}><Icon name="chevron-right" size={14} /></span>
            <span class="group-title">{t("form.properties")}</span>
            <span class="group-count">{t("form.propertiesFilled", { filled: groupFilled, count: properties.length })}</span>
          </button>
          {#if shown}
            <p class="muted small">{t("form.propertiesHint")}</p>
            <div class="grid" id="properties-grid">
              {#each properties as field (field.key)}{@render cell(field)}{/each}
            </div>
          {/if}
        </div>
      {/if}
    {/if}
    {#if keys}
      <div class="group">
        <p class="group-title">{t("document.heading")}</p>
        <div class="grid">
          <div class="cell">
            <p class="label" id="history-label">{t("document.history")}</p>
            <div class="history">
              <span class="summary">
                {newest
                  ? t("document.newest", { version: newest.version, count: history.length })
                  : t("document.noHistory")}
              </span>
              <Button size="small" disabled={toolsDisabled} onclick={onnewversion}>{t("version.button")}</Button>
              <IconButton icon="lines" label={t("history.open")} disabled={toolsDisabled} onclick={onhistory} />
            </div>
          </div>
          {#if withAuthor}
            <div class="cell">
              <label class="label" for="document-author">{t("field.author")}</label>
              <textarea id="document-author" rows="2" bind:value={keys.author} placeholder={t("document.authorsHint")}></textarea>
            </div>
          {/if}
          <div class="cell">
            <label class="label" for="document-toc">{t("document.toc")}</label>
            <Select
              id="document-toc"
              options={[
                ...(tocSet ? [] : [{ value: "", label: t("document.tocUnset") }]),
                { value: "true", label: t("document.tocYes") },
                { value: "false", label: t("document.tocNo") },
              ]}
              value={keys.toc}
              onchange={(value) => keys && (keys.toc = value as DocumentKeys["toc"])}
            />
          </div>
          <div class="cell">
            <label class="label" for="document-lang">{t("field.lang")}</label>
            <input
              id="document-lang"
              type="text"
              readonly
              value={documentLang ?? ""}
              placeholder={t("document.langUnset", { lang: lang.toUpperCase() })}
            />
          </div>
        </div>
      </div>
    {/if}
  </div>
  <label class="check footer">
    <input type="checkbox" bind:checked={writeBack} />
    {t("form.writeBack")}
  </label>
</section>

<style>
  .fields {
    display: flex;
    flex-direction: column;
    min-width: 0;
    border-radius: var(--radius-card);
    background: var(--card);
    box-shadow: var(--shadow-card);
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 4px 12px;
    padding: 16px 22px 14px;
    border-bottom: 1px solid var(--rule);
  }

  header .step-title {
    margin: 0;
  }

  .source {
    color: var(--muted);
    font-size: 12px;
  }

  .mono {
    font-family: var(--font-mono);
    font-size: 11.5px;
  }

  .content {
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 18px 22px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(var(--form-cols, 2), minmax(0, 1fr));
    align-items: start;
    gap: 16px 18px;
  }

  .narrow .grid {
    grid-template-columns: minmax(0, 1fr);
  }

  .cell {
    min-width: 0;
  }

  .label {
    display: block;
    margin-bottom: 6px;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }

  .required,
  .default {
    color: var(--jade);
  }

  textarea {
    min-height: 72px;
    line-height: 1.45;
    resize: vertical;
  }

  input.title {
    height: 48px;
    color: var(--title);
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.015em;
  }

  .note {
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 12px;
  }

  input[readonly],
  textarea[readonly] {
    opacity: 0.65;
    cursor: default;
  }

  .muted {
    margin: 0;
    color: var(--muted);
  }

  .group {
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding-top: 14px;
    border-top: 1px solid var(--rule);
  }

  .group-head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .group-title {
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
  }

  p.group-title {
    margin: 0;
  }

  .history {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 34px;
  }

  .history .summary {
    flex: 1;
    min-width: 0;
    color: var(--muted);
    font-size: 12.5px;
  }

  .group-count {
    margin-left: auto;
    color: var(--muted);
    font-size: 12px;
  }

  .chevron {
    display: inline-flex;
    color: var(--muted);
    transition: transform 0.15s;
  }

  .chevron.turned {
    transform: rotate(90deg);
  }

  .small {
    font-size: 12px;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 10px;
    font-size: 13.5px;
    cursor: pointer;
  }

  .footer {
    margin-top: auto;
    padding: 13px 22px;
    border-top: 1px solid var(--rule);
  }
</style>
