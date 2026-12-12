<!-- 03 Document fields (Markdown input): the fields of the profile variant under their
     labels, prefilled from the front matter, with how many are filled, and the box that
     saves the values to the Markdown file. The title and subtitle take the full width; the
     other fields go in columns, one when the card is narrow. The document property fields
     (4.10) are in a group of their own, closed until the document or a missing field needs it. -->
<script lang="ts">
  import type { FormField } from "$lib/api";
  import { fileName, filledCount } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Select from "$lib/ui/Select.svelte";

  interface Props {
    /** The Markdown file the values come from. */
    input: string;
    fields: FormField[];
    /** The fields that write a document property, shown in their own group. */
    properties?: FormField[];
    /** The label of each field, by key. */
    labels: Record<string, string>;
    /** Field values by key, as the user sees them. */
    values: Record<string, string>;
    /** Keys of the required fields still empty. */
    missing: string[];
    writeBack: boolean;
  }

  let { input, fields, properties = [], labels, values = $bindable(), missing, writeBack = $bindable() }: Props = $props();

  const id = (key: string) => `field-${key}`;
  /** The card's width in CSS pixels: below 600, columns would wrap long labels on several lines. */
  let width = $state(0);
  /** Fields shown alone on their line, the title larger. */
  const WIDE = ["title", "subtitle"];
  const wide = $derived(fields.filter((field) => WIDE.includes(field.key)));
  const rest = $derived(fields.filter((field) => !WIDE.includes(field.key)));
  const everything = $derived([...fields, ...properties]);
  const filled = $derived(filledCount(everything, values));
  /** The group is open when asked, and while a required property field is empty. */
  let open = $state(false);
  const shown = $derived(open || properties.some((field) => missing.includes(field.key)));
  const groupFilled = $derived(filledCount(properties, values));

  function choices(field: FormField) {
    const empty = field.default ? t("form.default", { value: field.default }) : "—";
    return [{ value: "", label: empty }, ...field.options.map((option) => ({ value: option, label: option }))];
  }
</script>

{#snippet cell(field: FormField)}
  <div class="cell">
    <label class="label" for={id(field.key)}>
      {labels[field.key]}
      {#if field.required}<span class="required">· {t("form.required")}</span>{/if}
    </label>
    {#if field.options.length > 0}
      <Select
        id={id(field.key)}
        options={choices(field)}
        value={values[field.key] ?? ""}
        onchange={(value) => (values[field.key] = value)}
      />
    {:else}
      <input
        id={id(field.key)}
        type="text"
        class:title={field.key === "title"}
        bind:value={values[field.key]}
        placeholder={field.default ? t("form.default", { value: field.default }) : ""}
        required={field.required && !field.default}
        aria-invalid={missing.includes(field.key)}
      />
    {/if}
  </div>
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
    align-items: end;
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

  .required {
    color: var(--jade);
  }

  input.title {
    height: 48px;
    color: var(--title);
    font-size: 20px;
    font-weight: 600;
    letter-spacing: -0.015em;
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
