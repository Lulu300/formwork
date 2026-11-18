<!-- A preview that could not be made (08-11, D11): the template stays in the profile; the
     engine's message with its technical detail apart, and "Retry", whose preview is saved
     at once. -->
<script lang="ts">
  import TechnicalDetail from "$lib/components/TechnicalDetail.svelte";
  import { t } from "$lib/i18n/current.svelte";
  import { renderInBackground } from "$lib/profiles.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Modal from "$lib/ui/Modal.svelte";

  interface Props {
    id: string;
    lang: string;
    /** The engine's message, in the UI language. */
    message: string;
    /** What the engine or the system reported, when there is a technical detail. */
    detail?: string;
    onclose: () => void;
  }

  let { id, lang, message, detail, onclose }: Props = $props();

  let open = $state(true);
</script>

<Modal bind:open title={t("preview.failedTitle", { lang: lang.toUpperCase() })} {onclose}>
  <p>{t("preview.failedText")}</p>
  <p class="message">{message}</p>
  {#if detail}
    <TechnicalDetail {detail} />
  {/if}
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

  .message {
    font-size: 12.5px;
    overflow-wrap: anywhere;
  }

  .hint {
    color: var(--muted);
    font-size: 12.5px;
  }
</style>
