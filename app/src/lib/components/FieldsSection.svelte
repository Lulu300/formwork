<!-- Step 3 (Markdown input): the profile fields, prefilled from the front matter. -->
<script lang="ts">
  import type { FormField } from "$lib/api";
  import { fieldLabel, t } from "$lib/i18n/current.svelte";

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
</script>

<section aria-labelledby="fields-heading">
  <h2 id="fields-heading">{t("form.heading")}</h2>
  {#if fields.length === 0}
    <p class="muted">{t("form.empty")}</p>
  {:else}
    <div class="grid">
      {#each fields as field (field.key)}
        {@const invalid = missing.includes(field.key)}
        <label for={id(field.key)}>
          {fieldLabel(field.key)}
          {#if field.required}<span class="required">({t("form.required")})</span>{/if}
        </label>
        {#if field.options.length > 0}
          <select id={id(field.key)} bind:value={values[field.key]} aria-invalid={invalid}>
            <option value="">
              {field.default ? t("form.default", { value: field.default }) : "—"}
            </option>
            {#each field.options as option (option)}
              <option value={option}>{option}</option>
            {/each}
          </select>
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
      {/each}
    </div>
  {/if}

  {#if missing.length > 0}
    <p class="missing" role="status">
      {t("form.missing", { fields: missing.map(fieldLabel).join(", ") })}
    </p>
    <label class="check">
      <input type="checkbox" bind:checked={allowMissing} />
      {t("form.allowMissing")}
    </label>
  {/if}
  <label class="check">
    <input type="checkbox" bind:checked={writeBack} />
    {t("form.writeBack")}
  </label>
</section>

<style>
  .grid {
    display: grid;
    grid-template-columns: minmax(8rem, max-content) 1fr;
    align-items: center;
    gap: 0.5rem 0.75rem;
  }

  .required {
    color: var(--muted);
    font-size: 0.85rem;
    margin-left: 0.25rem;
  }

  [aria-invalid="true"] {
    border-color: var(--danger);
    background: var(--danger-soft);
  }

  .missing {
    color: var(--danger);
    margin: 0.75rem 0 0.25rem;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    margin-top: 0.5rem;
  }

  .muted {
    color: var(--muted);
  }
</style>
