<!-- The result card under Convert (03-03): every file written with Open and Show in folder
     (a web page opens in the default browser), the PDF tagged "Word" or "thème" by where it
     comes from, what else happened, and the warnings by ID. A partial result says that the PDF
     was not written, with its error and "Retry the PDF": it never looks like a success. -->
<script lang="ts">
  import type { Converted } from "#lib/api/convert.ts";
  import type { Output } from "#lib/api/results.ts";
  import { type ResultFile, fileName, resultFiles } from "../convert";
  import { t } from "#lib/i18n/current.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import IconButton from "#lib/ui/IconButton.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import { pdfMadeBy, pdfSourceTag, revealLabel } from "#lib/work.svelte.ts";
  import WarningList from "./WarningList.svelte";

  interface Props {
    result: Output<Converted>;
    input: string;
    /** When the conversion ended. */
    at: Date;
    /** The PDF is being exported again. */
    retrying: boolean;
    onopen: (path: string) => void;
    onreveal: (path: string) => void;
    onretry: () => void;
    ondetail: () => void;
  }

  let { result, input, at, retrying, onopen, onreveal, onretry, ondetail }: Props = $props();

  const converted = $derived(result.value);
  const files = $derived(resultFiles(converted));
  const failure = $derived(converted.pdf_error);
  const time = $derived(at.toLocaleTimeString(document.documentElement.lang || undefined, { hour: "2-digit", minute: "2-digit" }));
  const notes = $derived(
    [
      converted.input_updated ? t("convert.inputUpdated", { name: fileName(input) }) : null,
      converted.pdf && converted.pdf_engine && converted.pdf_engine !== "auto" ? pdfMadeBy(converted.pdf_engine) : null,
    ].filter((note) => note !== null),
  );

  function tag(file: ResultFile): string {
    if (file.kind === "review") return "MD";
    if (file.kind === "image") return "IMG";
    if (file.kind === "pdf") return "PDF";
    if (file.kind === "html") return "HTML";
    return file.path.toLowerCase().endsWith(".docx") ? "DOCX" : "MD";
  }

  function kind(file: ResultFile): string {
    return file.kind === "review" ? t("result.review") : file.kind === "image" ? t("result.image") : "";
  }
</script>

<section class="result" class:partial={failure} aria-labelledby="result-title">
  <header>
    <span class="icon"><Icon name={failure ? "warn" : "done"} size={16} /></span>
    <h2 id="result-title">{t(failure ? "work.partial" : "work.done")}</h2>
    <span class="time">{time}</span>
  </header>
  <ul>
    {#each files as file (file.path)}
      <li>
        <span class="tag" aria-hidden="true">{tag(file)}</span>
        <span class="name" title={file.path}>
          {kind(file)} {fileName(file.path)}
          {#if file.engine}<span class="source">{pdfSourceTag(file.engine)}</span>{/if}
        </span>
        <Button size="small" onclick={() => onopen(file.path)}>{t("convert.open")}</Button>
        <IconButton
          icon="folder"
          size="small"
          label={`${revealLabel()} · ${fileName(file.path)}`}
          onclick={() => onreveal(file.path)}
        />
      </li>
    {/each}
    {#if failure}
      <li class="failed">
        <span class="tag" aria-hidden="true">PDF</span>
        <span class="name">
          <b>{t("work.pdfNotWritten")}</b>
          <span class="why">{failure.message}</span>
        </span>
      </li>
    {/if}
  </ul>
  {#if failure}
    <div class="retry">
      <Button size="small" variant="primary" disabled={retrying} onclick={onretry}>
        {#if retrying}<Spinner label={t("convert.busyPdf")} />{/if}
        {t("work.retryPdf")}
      </Button>
      <button type="button" class="link" onclick={ondetail}>{t("preview.details")}</button>
    </div>
  {/if}
  {#if notes.length > 0 || result.warnings.length > 0}
    <div class="notes">
      {#each notes as note (note)}<p>{note}</p>{/each}
      <WarningList warnings={result.warnings} />
    </div>
  {/if}
</section>

<style>
  .result {
    border-radius: var(--radius-card);
    background: var(--res-bg);
    box-shadow: 0 0 0 1px var(--res-edge);
  }

  .result.partial {
    background: var(--warn-soft);
    box-shadow: 0 0 0 1px color-mix(in srgb, var(--warn) 40%, transparent);
  }

  header {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 14px 10px;
  }

  .icon {
    display: grid;
    color: var(--jade);
  }

  .partial .icon {
    color: var(--warn);
  }

  h2 {
    margin: 0;
    color: var(--head);
    font-size: 15px;
    font-weight: 600;
  }

  .time {
    margin-left: auto;
    color: var(--muted);
    font-size: 12px;
  }

  ul {
    margin: 0;
    padding: 0 14px;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 0;
    border-top: 1px solid var(--res-rule);
  }

  .partial li {
    border-top-color: color-mix(in srgb, var(--warn) 22%, transparent);
  }

  .tag {
    flex: none;
    padding: 2px 5px;
    border-radius: 4px;
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--muted);
    font-family: var(--font-mono);
    font-size: 9.5px;
    font-weight: 600;
  }

  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    color: var(--ink);
    font-size: 13px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .source {
    margin-left: 6px;
    color: var(--muted);
    font-size: 11px;
  }

  .failed .name {
    display: flex;
    flex-direction: column;
    white-space: normal;
  }

  .failed b {
    color: var(--warn);
    font-weight: 600;
  }

  .why {
    color: var(--muted);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .retry {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 4px 14px 12px;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--link);
    font-size: 12.5px;
    font-weight: 600;
    text-decoration: underline;
    text-decoration-color: var(--line-in);
    text-underline-offset: 3px;
    cursor: pointer;
  }

  .notes {
    padding: 10px 14px 12px;
    border-top: 1px solid var(--res-rule);
    color: var(--muted);
    font-size: 12px;
  }

  .notes p {
    margin: 0;
    overflow-wrap: anywhere;
  }
</style>
