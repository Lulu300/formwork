<!-- 04 Output: the formats in the heading, the folder with "Modify…", the exact files the
     conversion will write (D22), then Convert and what follows it. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import { type DocumentFormat, type Outputs, fileName, folderOf } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";
  import { fileStem } from "$lib/profiles";
  import Button from "$lib/ui/Button.svelte";
  import PathField from "$lib/ui/PathField.svelte";

  interface Props {
    /** The document format the input converts to. */
    format: DocumentFormat;
    outputs: Outputs;
    /** The folder the files go to. */
    folder: string;
    /** The files the conversion will write, once known: the document, then the PDF. */
    planned: string[];
    /** A folder was chosen for this file, instead of the Settings one. */
    chosen: boolean;
    disabled: boolean;
    ontoggle: (box: keyof Outputs, checked: boolean) => void;
    onchange: () => void;
    onreset: () => void;
    /** The Convert button and what follows it. */
    children: Snippet;
  }

  let { format, outputs, folder, planned, chosen, disabled, ontoggle, onchange, onreset, children }: Props =
    $props();

  const only = $derived(outputs.document !== outputs.pdf);
  const boxes = $derived([
    { box: "document" as const, label: t(format === "docx" ? "work.word" : "work.markdown"), ext: `.${format}` },
    { box: "pdf" as const, label: "PDF", ext: ".pdf" },
  ]);
</script>

<section class="output" aria-labelledby="output-title">
  <header>
    <h2 id="output-title" class="step-title"><span class="step">04</span>{t("output.heading")}</h2>
    <div class="formats" role="group" aria-label={t("work.formats")}>
      {#each boxes as { box, label, ext } (box)}
        <label>
          <input
            type="checkbox"
            checked={outputs[box]}
            disabled={disabled || (only && outputs[box])}
            onchange={(event) => ontoggle(box, event.currentTarget.checked)}
          />
          {label}<span class="ext">{ext}</span>
        </label>
      {/each}
    </div>
  </header>

  <PathField kind="folder" name={fileName(folder)} path={folderOf(folder)}>
    <Button {disabled} onclick={onchange}>{t("work.modify")}</Button>
  </PathField>
  {#if chosen}
    <button type="button" class="reset" {disabled} onclick={onreset}>{t("output.reset")}</button>
  {/if}

  {#if planned.length > 0}
    <div class="files">
      <p class="label" id="output-files">{t("output.files")}</p>
      <ul aria-labelledby="output-files">
        {#each planned as path (path)}
          {@const stem = fileStem(path)}
          <li title={path}><span class="stem">{stem}</span><span>{fileName(path).slice(stem.length)}</span></li>
        {/each}
      </ul>
    </div>
  {/if}

  <div class="go">{@render children()}</div>
</section>

<style>
  .output {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
    padding: 15px 20px 18px;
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
  }

  header .step-title {
    margin: 0;
  }

  .formats {
    display: flex;
    gap: 14px;
    font-size: 13px;
  }

  .formats label {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    cursor: pointer;
  }

  .ext {
    color: var(--muted);
    font-family: var(--font-mono);
    font-size: 10.5px;
  }

  .reset {
    align-self: flex-start;
    padding: 0;
    border: 0;
    background: none;
    color: var(--link);
    font-size: 12px;
    font-weight: 600;
    text-decoration: underline;
    text-decoration-color: var(--line-in);
    text-underline-offset: 3px;
    cursor: pointer;
  }

  .label {
    margin: 0 0 4px;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* The stem gives way, never the extension: `.docx` and `.pdf` tell the files apart. */
  li {
    display: flex;
    color: var(--ink);
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.6;
    white-space: nowrap;
  }

  li > span {
    flex: none;
  }

  li > .stem {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .go {
    display: flex;
    flex-direction: column;
    gap: 12px;
    margin-top: 6px;
  }

  .go > :global(.button.large) {
    width: 100%;
  }
</style>
