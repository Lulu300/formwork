<!-- 04 Output: the formats, the folder with "Modify…", the exact files the conversion will
     write (D22), then Convert and what follows it. A profile with Word templates and a
     theme lists Word, PDF and Page web as rows, each enabled by what the language allows,
     and the PDF row switches between "from Word" and "Theme" (V4-D12); other profiles keep
     the boxes in the heading, with only the formats they allow. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import { type DocumentFormat, type Outputs, type PdfSource, fileName, folderOf } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";
  import { fileStem } from "../profiles/files";
  import Button from "$lib/ui/Button.svelte";
  import PathField from "$lib/ui/PathField.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";

  interface Props {
    /** The document format the input converts to. */
    format: DocumentFormat;
    outputs: Outputs;
    /** The boxes the profile variant allows. */
    allowed: Outputs;
    /** The rows layout, for a profile with Word templates and a theme. */
    rows: boolean;
    /** Where the PDF comes from. */
    pdfSource: PdfSource;
    /** The variant has both parts: the PDF row offers "from Word" and "Theme". */
    switchable: boolean;
    /** The name of the theme the PDF and the web page take, e.g. "Rapport"; `null` without a theme. */
    themeName: string | null;
    /** The language of the variant, as a sentence names it: why there is no Word output. */
    language: string;
    /** The tag of the PDF in the file list: `Word` or `thème`; `null` when there is one source only. */
    pdfTag: string | null;
    /** The folder the files go to. */
    folder: string;
    /** The files the conversion will write, once known: the document, then the PDF, then the web page. */
    planned: string[];
    /** A folder was chosen for this file, instead of the Settings one. */
    chosen: boolean;
    disabled: boolean;
    ontoggle: (box: keyof Outputs, checked: boolean) => void;
    onsource: (source: PdfSource) => void;
    onchange: () => void;
    onreset: () => void;
    /** The options of this conversion, between the files and the Convert button. */
    options?: Snippet;
    /** The Convert button and what follows it. */
    children: Snippet;
  }

  let {
    format,
    outputs,
    allowed,
    rows,
    pdfSource,
    switchable,
    themeName,
    language,
    pdfTag,
    folder,
    planned,
    chosen,
    disabled,
    ontoggle,
    onsource,
    onchange,
    onreset,
    options,
    children,
  }: Props = $props();

  type Box = keyof Outputs;
  const checkedCount = $derived([outputs.document, outputs.pdf, outputs.html].filter(Boolean).length);
  const boxes = $derived(
    [
      { box: "document" as Box, label: t(format === "docx" ? "work.word" : "work.markdown"), ext: `.${format}` },
      { box: "pdf" as Box, label: "PDF", ext: ".pdf" },
      { box: "html" as Box, label: t("work.webPage"), ext: ".html" },
    ].filter(({ box }) => rows || allowed[box]),
  );

  /** The note at the end of a row: why it is off, where the PDF comes from, or the theme. */
  function note(box: Box): string | null {
    if (box === "document") return allowed.document ? null : t("output.noWordTemplate", { lang: language });
    if (box === "html") return themeName ? t("output.themeName", { name: themeName }) : null;
    if (switchable) return null;
    return pdfSource === "theme" && rows ? t("output.fromTheme") : null;
  }

  /** The tag after a planned file: where its PDF comes from. */
  const tagOf = (path: string) => (pdfTag && path.toLowerCase().endsWith(".pdf") ? pdfTag : null);
</script>

{#snippet box(entry: (typeof boxes)[number])}
  <label class="box" class:off={!allowed[entry.box]}>
    <input
      type="checkbox"
      checked={outputs[entry.box]}
      disabled={disabled || !allowed[entry.box] || (checkedCount === 1 && outputs[entry.box])}
      onchange={(event) => ontoggle(entry.box, event.currentTarget.checked)}
    />
    {entry.label}<span class="ext">{entry.ext}</span>
  </label>
{/snippet}

<section class="output" aria-labelledby="output-title">
  <header>
    <h2 id="output-title" class="step-title"><span class="step">04</span>{t("output.heading")}</h2>
    {#if !rows}
      <div class="formats" role="group" aria-label={t("work.formats")}>
        {#each boxes as entry (entry.box)}{@render box(entry)}{/each}
      </div>
    {/if}
  </header>

  {#if rows}
    <ul class="rows" role="group" aria-label={t("work.formats")}>
      {#each boxes as entry (entry.box)}
        {@const said = note(entry.box)}
        <li>
          {@render box(entry)}
          {#if entry.box === "pdf" && switchable}
            <span class="from" id="output-pdf-from">{t("output.from")}</span>
            <span class="source">
              <SegmentedControl
                options={[
                  { value: "word", label: t("parts.word") },
                  { value: "theme", label: t("parts.theme") },
                ]}
                value={pdfSource}
                onchange={(value) => onsource(value as PdfSource)}
                labelledby="output-pdf-from"
              />
            </span>
          {:else if said}
            <span class="note" title={said}>{said}</span>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}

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
          {@const tag = tagOf(path)}
          <li title={path}>
            <span class="stem">{stem}</span><span>{fileName(path).slice(stem.length)}</span>
            {#if tag}<span class="tag">{tag}</span>{/if}
          </li>
        {/each}
      </ul>
    </div>
  {/if}

  {#if options}{@render options()}{/if}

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
    flex-wrap: wrap;
    gap: 4px 14px;
    font-size: 13px;
  }

  .box {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 6px;
    cursor: pointer;
  }

  .box.off {
    color: var(--muted);
    cursor: default;
  }

  .rows {
    margin: 0;
    padding: 0;
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 1px var(--line-in);
    font-size: 13.5px;
    list-style: none;
  }

  .rows li {
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 42px;
    padding: 4px 8px 4px 12px;
  }

  .rows li + li {
    border-top: 1px solid var(--rule);
  }

  .from,
  .note {
    margin-left: auto;
    color: var(--muted);
    font-size: 11.5px;
  }

  .note {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* A small switch, so that the row keeps the height of the others. */
  .source :global(.segmented) {
    height: 28px;
  }

  .source :global(.segmented button) {
    height: 22px;
    padding: 0 9px;
    font-size: 11.5px;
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

  .files ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* The stem gives way, never the extension: `.docx` and `.pdf` tell the files apart. */
  .files li {
    display: flex;
    align-items: baseline;
    color: var(--ink);
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.6;
    white-space: nowrap;
  }

  .files li > span {
    flex: none;
  }

  .files li > .stem {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .files .tag {
    margin-left: 8px;
    color: var(--muted);
    font-family: var(--font-sans);
    font-size: 11px;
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
