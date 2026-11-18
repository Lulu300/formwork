<!-- A preview that could not be made (08-11, D11): the template stays in the profile; the
     engine's message, and "Retry", whose preview is saved at once. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import { renderInBackground } from "$lib/profiles.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Modal from "$lib/ui/Modal.svelte";

  interface Props {
    id: string;
    lang: string;
    /** The engine's message. */
    message: string;
    onclose: () => void;
  }

  let { id, lang, message, onclose }: Props = $props();

  let open = $state(true);
</script>

<Modal bind:open title={t("preview.failedTitle", { lang: lang.toUpperCase() })} {onclose}>
  <p>{t("preview.failedText")}</p>
  <details>
    <summary>{t("preview.details")}</summary>
    <pre>{message}</pre>
  </details>
  <p class="hint">{t("editor.savedAtOnce")}</p>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.close")}</Button>
    <Button
      variant="primary"
      onclick={() => {
        renderInBackground(id, lang);
        open = false;
      }}
    >
      {t("preview.retry")}
    </Button>
  {/snippet}
</Modal>

<style>
  p {
    margin: 0;
  }

  .hint {
    color: var(--muted);
    font-size: 12.5px;
  }

  summary {
    color: var(--muted);
    font-size: 12.5px;
    cursor: pointer;
  }

  pre {
    margin: 6px 0 0;
    padding: 8px 10px;
    border-radius: var(--radius-sm);
    background: var(--fill);
    font-family: var(--font-mono);
    font-size: 11.5px;
    white-space: pre-wrap;
    user-select: text;
  }
</style>
