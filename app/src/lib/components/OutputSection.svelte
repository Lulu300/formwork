<!-- Step 4: the output formats, and every file the conversion will write. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import { type DocumentFormat, type Outputs, fileName, folderOf } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import ChoiceChip from "$lib/ui/ChoiceChip.svelte";
  import PathField from "$lib/ui/PathField.svelte";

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
    /** The Convert button and what follows it. */
    children: Snippet;
  }

  let { format, outputs, folder, planned, picked, ontoggle, onchange, onreset, children }: Props =
    $props();

  const only = $derived(outputs.document !== outputs.pdf);
</script>

<Card title={t("output.heading")} step="04">
  <div class="formats">
    <ChoiceChip
      checked={outputs.document}
      disabled={only && outputs.document}
      onchange={(checked) => ontoggle("document", checked)}
    >
      {t(format === "docx" ? "output.docx" : "output.md")}
    </ChoiceChip>
    <ChoiceChip
      checked={outputs.pdf}
      disabled={only && outputs.pdf}
      onchange={(checked) => ontoggle("pdf", checked)}
    >
      {t("output.pdf")}
    </ChoiceChip>
  </div>

  <div id="output-files" class="files">
    {#if planned.length > 0}
      <p class="label">{t("output.files")}</p>
      <ul>
        {#each planned as path (path)}
          <li>
            <span class="sr-only">{t("output.planned", { name: fileName(path), folder: folderOf(path) })}</span>
            <div aria-hidden="true"><PathField kind="file" name={fileName(path)} path={folderOf(path)} /></div>
          </li>
        {/each}
      </ul>
    {:else}
      <PathField kind="folder" name={fileName(folder)} path={folder} />
      <p class="note">{t(format === "docx" ? "output.defaultDocx" : "output.defaultMd", { folder })}</p>
    {/if}
  </div>
  <div class="row">
    <Button onclick={onchange} aria-describedby="output-files">{t("output.change")}</Button>
    {#if picked}
      <Button onclick={onreset}>{t("output.reset")}</Button>
    {/if}
  </div>
  <div class="go">{@render children()}</div>
</Card>

<style>
  .formats {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-bottom: 14px;
  }

  .files {
    margin-bottom: 10px;
  }

  .label {
    margin: 0 0 6px;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .note {
    margin: 6px 0 0;
    color: var(--muted);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .go {
    margin-top: 16px;
  }
</style>
