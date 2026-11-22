<!-- Shows, above whatever tab is on screen, the window of a PDF that could not be made
     (`pdfFailures`) and the existing-file question of a home "Retry the PDF"
     (`retryQuestion`), which that window can ask too. Lives once in the shell. -->
<script lang="ts">
  import ExistingDialog from "$lib/components/ExistingDialog.svelte";
  import PdfFailedDialog from "$lib/components/PdfFailedDialog.svelte";
  import { retryQuestion } from "$lib/history.svelte";
  import { closePdfFailure, pdfFailures, retryShownPdf } from "$lib/pdf-failure.svelte";
</script>

{#if pdfFailures.current}
  {@const shown = pdfFailures.current}
  <PdfFailedDialog
    input={shown.input}
    document={shown.document}
    failure={shown.failure}
    retrying={pdfFailures.retrying}
    onretry={retryShownPdf}
    onclose={() => closePdfFailure(shown.document)}
  />
{/if}
{#if retryQuestion.current}
  {@const question = retryQuestion.current}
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
{/if}
