<!-- Step 4: the output check boxes, and every file the conversion will write. -->
<script lang="ts">
  import { type DocumentFormat, type Outputs, fileName, folderOf } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";

  interface Props {
    /** The document format the input converts to. */
    format: DocumentFormat;
    outputs: Outputs;
    /** The folder the files go to when their paths are not known yet. */
    folder: string;
    /** The files the conversion will write, once known: the document, then the PDF. */
    planned: string[];
    /** A path was picked with the save dialog. */
    picked: boolean;
    ontoggle: (box: keyof Outputs, checked: boolean) => void;
    onchange: () => void;
    onreset: () => void;
  }

  let { format, outputs, folder, planned, picked, ontoggle, onchange, onreset }: Props = $props();

  const only = $derived(outputs.document !== outputs.pdf);
</script>

<section aria-labelledby="output-heading">
  <h2 id="output-heading">{t("output.heading")}</h2>
  <div class="boxes">
    <label class="check">
      <input
        type="checkbox"
        checked={outputs.document}
        disabled={only && outputs.document}
        onchange={(event) => ontoggle("document", event.currentTarget.checked)}
      />
      {t(format === "docx" ? "output.docx" : "output.md")}
    </label>
    <label class="check">
      <input
        type="checkbox"
        checked={outputs.pdf}
        disabled={only && outputs.pdf}
        onchange={(event) => ontoggle("pdf", event.currentTarget.checked)}
      />
      {t("output.pdf")}
    </label>
  </div>

  <div id="output-files">
    {#if planned.length > 0}
      <p class="label">{t("output.files")}</p>
      <ul>
        {#each planned as path (path)}
          <li>{t("output.planned", { name: fileName(path), folder: folderOf(path) })}</li>
        {/each}
      </ul>
    {:else}
      <p class="path">
        {t(format === "docx" ? "output.defaultDocx" : "output.defaultMd", { folder })}
      </p>
    {/if}
  </div>
  <div class="row">
    <button type="button" onclick={onchange} aria-describedby="output-files">
      {t("output.change")}
    </button>
    {#if picked}
      <button type="button" onclick={onreset}>{t("output.reset")}</button>
    {/if}
  </div>
</section>

<style>
  p {
    margin: 0 0 0.5rem;
  }

  .boxes {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1.5rem;
    margin-bottom: 0.75rem;
  }

  .check {
    display: flex;
    align-items: center;
    gap: 0.5rem;
  }

  .label {
    font-weight: 600;
  }

  ul {
    margin: 0 0 0.75rem;
    padding-left: 1.25rem;
    color: var(--muted);
    overflow-wrap: anywhere;
  }

  .path {
    color: var(--muted);
    overflow-wrap: anywhere;
  }

  .row {
    display: flex;
    gap: 0.5rem;
  }
</style>
