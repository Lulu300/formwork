<!-- Step 5: every file the conversion wrote, and its warnings as `ID: message`. -->
<script lang="ts">
  import type { Converted, Output, Warning } from "$lib/api";
  import { ENGINE_NAMES, type ResultFile, fileName, resultFiles } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";

  interface Props {
    result: Output<Converted>;
    input: string;
    onopen: (path: string) => void;
    onreveal: (path: string) => void;
  }

  let { result, input, onopen, onreveal }: Props = $props();

  const converted = $derived(result.value);
  const files = $derived(resultFiles(converted));

  function label(file: ResultFile): string {
    switch (file.kind) {
      case "document":
        return t("result.document");
      case "pdf":
        return file.engine
          ? t("result.pdfWith", { engine: ENGINE_NAMES[file.engine] })
          : t("result.pdf");
      case "review":
        return t("result.review");
      case "image":
        return t("result.image");
    }
  }

  function where(warning: Warning): string {
    const location = warning.location;
    return location && "line" in location ? ` (${t("warnings.line", { line: location.line })})` : "";
  }
</script>

<section class="result">
  <p class="done">{t("result.heading", { count: files.length })}</p>
  <ul class="files">
    {#each files as file (file.path)}
      <li>
        <p><span class="kind">{label(file)}</span> {file.path}</p>
        <div class="row">
          <button type="button" onclick={() => onopen(file.path)}>{t("convert.open")}</button>
          <button type="button" onclick={() => onreveal(file.path)}>{t("convert.reveal")}</button>
        </div>
      </li>
    {/each}
  </ul>
  {#if converted.input_updated}
    <p>{t("convert.inputUpdated", { name: fileName(input) })}</p>
  {/if}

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

  .files {
    margin: 0 0 0.5rem;
    padding: 0;
    list-style: none;
  }

  .files li + li {
    margin-top: 0.75rem;
  }

  .kind {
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
