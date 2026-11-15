<!-- An in-app window on a native modal <dialog>: a header with the title and ✕, a content
     that scrolls, and a footer with the buttons. Escape and ✕ close it; the focus stays
     inside while it is open and comes back where it was. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import { t } from "$lib/i18n/current.svelte";
  import IconButton from "./IconButton.svelte";

  interface Props {
    /** The window is shown; closing it sets this to `false`. */
    open: boolean;
    title: string;
    /** Runs when the window closes, by ✕, Escape or `open = false`. */
    onclose?: () => void;
    /** 420 px for a short form or question, 560 px for more. */
    width?: "narrow" | "wide";
    children: Snippet;
    footer?: Snippet;
  }

  let { open = $bindable(), title, onclose, width = "narrow", children, footer }: Props = $props();

  const id = $props.id();
  let dialog = $state<HTMLDialogElement>();

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) {
      dialog.showModal();
      // Start in the content, e.g. the first field, rather than on ✕.
      dialog.querySelector<HTMLElement>(".body :is(input, select, textarea, button)")?.focus();
    } else if (!open && dialog.open) dialog.close();
  });
</script>

<dialog
  bind:this={dialog}
  class="modal {width}"
  aria-labelledby="{id}-title"
  onclose={() => {
    open = false;
    onclose?.();
  }}
>
  <header>
    <h2 id="{id}-title">{title}</h2>
    <IconButton icon="close" label={t("dialog.close")} onclick={() => (open = false)} />
  </header>
  <div class="body">{@render children()}</div>
  {#if footer}<footer>{@render footer()}</footer>{/if}
</dialog>

<style>
  .modal {
    flex-direction: column;
    max-width: calc(100% - 40px);
    max-height: calc(100% - 32px);
    padding: 0;
    overflow: hidden;
    border: 0;
    border-radius: var(--radius-dialog);
    background: var(--card);
    box-shadow: 0 0 0 1px var(--card-edge), 0 24px 60px rgba(10, 25, 18, 0.28);
    color: var(--ink);
  }

  .modal[open] {
    display: flex;
  }

  .narrow {
    width: 420px;
  }

  .wide {
    width: 560px;
  }

  .modal::backdrop {
    background: rgba(14, 26, 21, 0.32);
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .modal {
    box-shadow: 0 0 0 1px var(--jade-edge), 0 24px 60px rgba(0, 0, 0, 0.6);
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .modal::backdrop {
    background: rgba(0, 0, 0, 0.62);
  }

  header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 16px 12px 20px;
    border-bottom: 1px solid var(--rule);
  }

  h2 {
    flex: 1;
    margin: 0;
    font-size: 17px;
  }

  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 10px;
    min-height: 0;
    padding: 16px 20px;
    overflow: auto;
  }

  footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 16px 14px 20px;
    border-top: 1px solid var(--rule);
  }
</style>
