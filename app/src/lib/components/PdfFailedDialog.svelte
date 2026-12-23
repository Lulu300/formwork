<!-- The window of a partial result (08-02): the document or the web page was written,
     the PDF was not. It shows the engine's error with its technical detail, which can be
     copied, and "Retry the PDF". -->
<script lang="ts">
  import type { PdfError } from "#lib/api/convert.ts";
  import TechnicalDetail from "#lib/components/TechnicalDetail.svelte";
  import { isWebPage } from "../conversion-result";
  import { fileName, folderOf } from "../convert";
  import { t } from "#lib/i18n/current.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import { CopyFeedback } from "#lib/ui/copy.svelte.ts";
  import Icon from "#lib/ui/Icon.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";

  interface Props {
    input: string;
    /** The document, or with a theme the web page, written. */
    document: string;
    failure: PdfError;
    retrying: boolean;
    onretry: () => void;
    onclose: () => void;
  }

  let { input, document: written, failure, retrying, onretry, onclose }: Props = $props();

  let open = $state(true);
  const detailCopy = new CopyFeedback();
</script>

<Modal bind:open title={t("work.failedTitle")} subtitle={fileName(input)} {onclose}>
  <div class="row ok">
    <Icon name="done" size={16} />
    <span>
      <b>{t(isWebPage(written) ? "work.pageWritten" : "work.documentWritten")}</b>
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
    <TechnicalDetail detail={failure.detail} />
  {/if}
  {#snippet footer()}
    <button type="button" class="link" onclick={() => detailCopy.copyText(failure.detail)}>
      {t(detailCopy.copied ? "work.copied" : "work.copyDetail")}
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
