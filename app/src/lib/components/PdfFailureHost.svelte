<!-- Shows, above whatever tab is on screen, the window of a PDF that could not be made
     (`pdfFailures`) and the existing-file question of a home "Retry the PDF"
     (`retryQuestion`), which that window can ask too. Lives once in the shell. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import LoadFailed from "#lib/ui/LoadFailed.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import { retryQuestion } from "#lib/history.svelte.ts";
  import { closePdfFailure, pdfFailures, retryShownPdf } from "#lib/pdf-failure.svelte.ts";
</script>

{#if pdfFailures.current}
  {@const shown = pdfFailures.current}
  {#await import("#lib/components/PdfFailedDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: PdfFailedDialog }}
    <PdfFailedDialog
      input={shown.input}
      document={shown.document}
      failure={shown.failure}
      retrying={pdfFailures.retrying}
      onretry={retryShownPdf}
      onclose={() => closePdfFailure(shown.document)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}
{#if retryQuestion.current}
  {@const question = retryQuestion.current}
  {#await import("#lib/components/ExistingDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: ExistingDialog }}
    <ExistingDialog
      existing={question.existing}
      kept={question.kept}
      onanswer={(answer) => {
        // Read before the window goes: `question` follows `retryQuestion.current`.
        const { resolve } = question;
        retryQuestion.current = null;
        resolve(answer);
      }}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}
