<!-- "Check" of the work screen (WP-187b): the warnings `formwork check` gives the Markdown
     file, with the same messages, each with its line, or that it found nothing. Nothing is
     written. "Check again" reads the file again, e.g. after an edit. -->
<script lang="ts">
  import { untrack } from "svelte";

  import type { Warning } from "$lib/api/results";
  import * as documentsApi from "$lib/api/documents";
  import * as resultsApi from "$lib/api/results";
  import { fileName } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import WarningList from "./WarningList.svelte";

  interface Props {
    /** The Markdown file. */
    input: string;
    onclose: () => void;
  }

  let { input, onclose }: Props = $props();

  let open = $state(true);
  let warnings = $state.raw<Warning[] | null>(null);
  let failure = $state<string | null>(null);

  async function check() {
    warnings = null;
    failure = null;
    try {
      warnings = await documentsApi.checkFile(input);
    } catch (e) {
      failure = t("error.prefix", { message: resultsApi.commandError(e).message });
    }
  }

  // Once, when the window opens.
  $effect(() => untrack(() => void check()));
</script>

<Modal bind:open title={t("fileCheck.title")} subtitle={fileName(input)} width="wide" {onclose}>
  {#if failure}
    <p class="failure" role="alert">{failure}</p>
  {:else if warnings === null}
    <p class="status" role="status"><Spinner label={t("fileCheck.busy")} />{t("fileCheck.busy")}</p>
  {:else if warnings.length === 0}
    <p class="status"><Icon name="done" size={16} />{t("fileCheck.clean")}</p>
  {:else}
    <WarningList {warnings} />
  {/if}

  {#snippet footer()}
    <Button disabled={warnings === null && !failure} onclick={check}>{t("fileCheck.again")}</Button>
    <Button variant="primary" onclick={() => (open = false)}>{t("dialog.close")}</Button>
  {/snippet}
</Modal>

<style>
  .status {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    color: var(--muted);
    font-size: 13px;
  }

  .failure {
    margin: 0;
    color: var(--err);
    font-size: 13px;
  }
</style>
