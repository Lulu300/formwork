<!-- The window of a partial result (08-02, D18): the document was written, the PDF was not.
     It shows the engine's error with its technical detail, which can be copied, and
     "Retry the PDF". -->
<script lang="ts">
  import type { PdfError } from "$lib/api";
  import { fileName, folderOf } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";

  interface Props {
    input: string;
    /** The document written. */
    document: string;
    failure: PdfError;
    retrying: boolean;
    onretry: () => void;
    onclose: () => void;
  }

  let { input, document: written, failure, retrying, onretry, onclose }: Props = $props();

  let open = $state(true);
  let copied = $state(false);

  async function copy() {
    await navigator.clipboard.writeText(failure.detail).then(
      () => (copied = true),
      () => (copied = false),
    );
  }
</script>

<Modal bind:open title={t("work.failedTitle")} subtitle={fileName(input)} {onclose}>
  <div class="row ok">
    <Icon name="done" size={16} />
    <span>
      <b>{t("work.documentWritten")}</b>
      <small>{fileName(written)} · {fileName(folderOf(written))}</small>
    </span>
  </div>
  <div class="row failed">
    <Icon name="failed" size={16} />
    <span>
      <b>{t("work.pdfNotWritten")}</b>
      <small>{failure.message}</small>
    </span>
  </div>
  {#if failure.detail !== failure.message}
    <details>
      <summary>{t("preview.details")}</summary>
      <pre>{failure.detail}</pre>
    </details>
  {/if}
  {#snippet footer()}
    <button type="button" class="link" onclick={copy}>
      {t(copied ? "work.copied" : "work.copyDetail")}
    </button>
    <span class="spacer"></span>
    <Button onclick={() => (open = false)}>{t("dialog.close")}</Button>
    <Button variant="primary" disabled={retrying} onclick={onretry}>
      {#if retrying}<Spinner label={t("convert.busyPdf")} />{/if}
      {t("work.retryPdf")}
    </Button>
  {/snippet}
</Modal>

<style>
  .row {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 9px 12px;
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 1px var(--rule);
  }

  .row span {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .ok > :global(svg) {
    color: var(--jade);
  }

  .failed > :global(svg) {
    color: var(--warn);
  }

  b {
    font-size: 13px;
    font-weight: 600;
  }

  small {
    color: var(--muted);
    font-size: 11.5px;
    overflow-wrap: anywhere;
  }

  details {
    padding: 7px 12px;
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 1px var(--rule);
    font-size: 12.5px;
  }

  summary {
    cursor: pointer;
  }

  pre {
    max-height: 10rem;
    margin: 8px 0 2px;
    overflow: auto;
    font-family: var(--font-mono);
    font-size: 11px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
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

  .spacer {
    flex: 1;
  }
</style>
