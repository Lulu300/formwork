<!-- Step 5: every file the conversion wrote, and its warnings as `ID: message`. -->
<script lang="ts">
  import type { Converted, Output } from "$lib/api";
  import { ENGINE_NAMES, type ResultFile, fileName, resultFiles } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import WarningList from "./WarningList.svelte";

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
</script>

<section class="result">
  <p class="done"><Icon name="done" size={16} /> {t("result.heading", { count: files.length })}</p>
  <ul class="files">
    {#each files as file (file.path)}
      <li>
        <p><span class="kind">{label(file)}</span> <span class="path">{file.path}</span></p>
        <div class="row">
          <Button size="small" onclick={() => onopen(file.path)}>{t("convert.open")}</Button>
          <Button size="small" onclick={() => onreveal(file.path)}>{t("convert.reveal")}</Button>
        </div>
      </li>
    {/each}
  </ul>
  {#if converted.input_updated}
    <p class="updated">{t("convert.inputUpdated", { name: fileName(input) })}</p>
  {/if}

  <WarningList warnings={result.warnings} />
</section>

<style>
  .result {
    padding: 14px 16px;
    border-radius: var(--radius-card);
    background: var(--res-bg);
    box-shadow: 0 0 0 1px var(--res-edge);
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .done {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
    color: var(--title);
    font-weight: 600;
  }

  .done :global(svg) {
    color: var(--jade);
  }

  .files {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .files li {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px 0;
    border-top: 1px solid var(--res-rule);
  }

  .kind {
    color: var(--head);
    font-weight: 600;
  }

  .path {
    font-family: var(--font-mono);
    font-size: 11.5px;
  }

  .row {
    display: flex;
    gap: 8px;
  }

  .updated {
    padding-top: 10px;
    border-top: 1px solid var(--res-rule);
    font-size: 13px;
  }
</style>
