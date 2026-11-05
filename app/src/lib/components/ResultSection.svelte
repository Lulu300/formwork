<!-- Step 5: what the conversion wrote, and its warnings as `ID: message`. -->
<script lang="ts">
  import type { Converted, Output, Warning } from "$lib/api";
  import { fileName } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";

  interface Props {
    result: Output<Converted>;
    input: string;
    onopen: (path: string) => void;
    onreveal: (path: string) => void;
  }

  let { result, input, onopen, onreveal }: Props = $props();

  const converted = $derived(result.value);

  function where(warning: Warning): string {
    const location = warning.location;
    return location && "line" in location ? ` (${t("warnings.line", { line: location.line })})` : "";
  }
</script>

<section class="result">
  <p class="done">{t("convert.done", { path: converted.output })}</p>
  {#if converted.images.length > 0}
    <p>{t("convert.images", { count: converted.images.length })}</p>
  {/if}
  {#if converted.review}
    <p>{t("convert.review", { path: converted.review })}</p>
  {/if}
  {#if converted.input_updated}
    <p>{t("convert.inputUpdated", { name: fileName(input) })}</p>
  {/if}
  <div class="row">
    <button type="button" onclick={() => onopen(converted.output)}>{t("convert.open")}</button>
    <button type="button" onclick={() => onreveal(converted.output)}>{t("convert.reveal")}</button>
  </div>

  {#if result.warnings.length > 0}
    <h3>{t("warnings.heading", { count: result.warnings.length })}</h3>
    <ul class="warnings">
      {#each result.warnings as warning, index (index)}
        <li><code>{warning.id}</code>: {warning.message}{where(warning)}</li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .result p {
    margin: 0 0 0.5rem;
    overflow-wrap: anywhere;
  }

  .done {
    font-weight: 600;
  }

  .row {
    display: flex;
    gap: 0.5rem;
  }

  h3 {
    margin: 1rem 0 0.5rem;
    font-size: 1rem;
  }

  .warnings {
    margin: 0;
    padding: 0.5rem 0.75rem 0.5rem 1.75rem;
    max-height: 12rem;
    overflow: auto;
    border-radius: var(--radius);
    background: var(--warning-soft);
    font-size: 0.9rem;
  }

  .warnings li + li {
    margin-top: 0.25rem;
  }
</style>
