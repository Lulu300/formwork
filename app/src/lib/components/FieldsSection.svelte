<!-- Step 3 (Markdown input): the profile fields, prefilled from the front matter. -->
<script lang="ts">
  import type { FormField } from "$lib/api";
  import { fieldLabel, t } from "$lib/i18n/current.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Card from "$lib/ui/Card.svelte";
  import Select from "$lib/ui/Select.svelte";

  interface Props {
    fields: FormField[];
    /** Field values by key, as the user sees them. */
    values: Record<string, string>;
    /** Keys of the required fields still empty. */
    missing: string[];
    allowMissing: boolean;
    writeBack: boolean;
  }

  let {
    fields,
    values = $bindable(),
    missing,
    allowMissing = $bindable(),
    writeBack = $bindable(),
  }: Props = $props();

  const id = (key: string) => `field-${key}`;

  function choices(field: FormField) {
    const empty = field.default ? t("form.default", { value: field.default }) : "—";
    return [{ value: "", label: empty }, ...field.options.map((option) => ({ value: option, label: option }))];
  }
</script>

<Card title={t("form.heading")} step="03">
  {#if fields.length === 0}
    <p class="muted">{t("form.empty")}</p>
  {:else}
    <div class="grid">
      {#each fields as field (field.key)}
        {@const invalid = missing.includes(field.key)}
        <div class="cell">
          <label class="label" for={id(field.key)}>
            {fieldLabel(field.key)}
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
              bind:value={values[field.key]}
              placeholder={field.default ? t("form.default", { value: field.default }) : ""}
              required={field.required && !field.default}
              aria-invalid={invalid}
            />
          {/if}
        </div>
      {/each}
    </div>
  {/if}

  {#if missing.length > 0}
    <div class="missing">
      <Banner tone="warn">{t("form.missing", { fields: missing.map(fieldLabel).join(", ") })}</Banner>
      <label class="check">
        <input type="checkbox" bind:checked={allowMissing} />
        {t("form.allowMissing")}
      </label>
    </div>
  {/if}
  <label class="check footer">
    <input type="checkbox" bind:checked={writeBack} />
    {t("form.writeBack")}
  </label>
</Card>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(var(--form-cols, 2), minmax(0, 1fr));
    gap: 12px 14px;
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

  .missing {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin-top: 14px;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 9px;
    font-size: 13.5px;
    cursor: pointer;
  }

  .footer {
    margin: 16px -20px -18px;
    padding: 12px 20px;
    border-top: 1px solid var(--rule);
  }
</style>
