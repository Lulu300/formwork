<!-- A preview that could not be made (08-11): the template stays in the profile; the
     engine's message with its technical detail apart, and "Retry", whose preview is saved
     at once. The window stays open while the preview is made again, and says when the
     retry failed the same way, with the likely fix, rather than open again as it was. -->
<script lang="ts">
  import TechnicalDetail from "#lib/components/TechnicalDetail.svelte";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { retryRender } from "#lib/profiles.svelte.ts";
  import Banner from "#lib/ui/Banner.svelte";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";

  interface Props {
    id: string;
    lang: string;
    /** The engine's message, in the UI language. */
    message: string;
    /** What the engine or the system reported, when there is a technical detail. */
    detail?: string;
    /** The preview is being made again. */
    retrying: boolean;
    /** A retry failed with the same error. */
    again: boolean;
    onclose: () => void;
  }

  let { id, lang, message, detail, retrying, again, onclose }: Props = $props();

  let open = $state(true);
</script>

<Modal bind:open title={t("preview.failedTitle", { lang: lang.toUpperCase() })} {onclose}>
  <p>{t("preview.failedText")}</p>
  {#if again && !retrying}
    <Banner tone="warn">{t("preview.again")}</Banner>
  {/if}
  <p class="message">{message}</p>
  {#if detail}
    <TechnicalDetail {detail} />
  {/if}
  <p class="hint">{t("editor.savedAtOnce")}</p>
  {#snippet footer()}
    <Button variant={again ? "primary" : "outline"} onclick={() => (open = false)}>
      {t("dialog.close")}
    </Button>
    <Button variant={again ? "outline" : "primary"} disabled={retrying} onclick={() => retryRender(id, lang)}>
      {#if retrying}<Spinner label={t("preview.making")} />{/if}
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
