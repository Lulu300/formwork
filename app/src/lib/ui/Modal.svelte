<!-- An in-app window on a native modal <dialog>: a header with the title and ✕, a content
     that grows with its text up to the window height and then scrolls, and a footer with
     the buttons. Escape and ✕ close it; the focus stays
     inside while it is open and comes back where it was. A window of a tab or section not
     on screen opens when it shows. -->
<script lang="ts" module>
  /**
   * Whether an in-app window (a `Modal` or an `Alert`) is open. The screens take no drop
   * meanwhile: switching tabs would leave the window open in a hidden panel.
   */
  export function windowOpen(): boolean {
    return document.querySelector("dialog[open]") !== null;
  }
</script>

<script lang="ts">
  import { onDestroy, type Snippet } from "svelte";

  import { t } from "$lib/i18n/current.svelte";
  import IconButton from "./IconButton.svelte";

  interface Props {
    /** The window is shown; closing it sets this to `false`. */
    open: boolean;
    title: string;
    /** The full title for the tooltip and screen readers, when `title` is a short form of it. */
    fullTitle?: string;
    /** A line under the title, e.g. the file the window is about. */
    subtitle?: string;
    /** Controls in the header, before ✕. */
    actions?: Snippet;
    /** Runs when the window closes, by ✕, Escape or `open = false`. */
    onclose?: () => void;
    /** 420 px for a short form or question, 560 px for more, 860 px for pictures. */
    width?: "narrow" | "wide" | "large";
    children: Snippet;
    footer?: Snippet;
  }

  let {
    open = $bindable(),
    title,
    fullTitle,
    subtitle,
    actions,
    onclose,
    width = "narrow",
    children,
    footer,
  }: Props = $props();

  const id = $props.id();
  let dialog = $state<HTMLDialogElement>();

  $effect(() => {
    const shown = dialog;
    if (!shown) return;
    if (!open) {
      if (shown.open) shown.close();
      return;
    }
    if (shown.open) return;
    if (!shown.closest("[hidden]")) {
      showModal(shown);
      return;
    }
    // A window asked for in a tab or section not on screen, e.g. once a background task
    // ends, waits for it: opened there it would make the whole app inert, unseen.
    const watch = new MutationObserver(() => {
      if (shown.closest("[hidden]")) return;
      watch.disconnect();
      showModal(shown);
    });
    watch.observe(document.body, { attributes: true, attributeFilter: ["hidden"], subtree: true });
    return () => watch.disconnect();
  });

  function showModal(shown: HTMLDialogElement) {
    shown.showModal();
    // Start in the content, e.g. the first field, rather than on ✕.
    shown.querySelector<HTMLElement>(".body :is(input, select, textarea, button)")?.focus();
  }

  // Close a still-open modal before unmounting so native <dialog> restores focus even when
  // a caller unmounts the component directly on `bind:open`.
  onDestroy(() => {
    if (dialog?.open) dialog.close();
  });
</script>

<dialog
  bind:this={dialog}
  class="modal {width}"
  aria-labelledby={fullTitle ? undefined : `${id}-title`}
  aria-label={fullTitle}
  onclose={() => {
    open = false;
    onclose?.();
  }}
>
  <header>
    <div class="titles">
      <h2 id="{id}-title" title={fullTitle ?? title}>{title}</h2>
      {#if subtitle}<p class="subtitle" title={subtitle}>{subtitle}</p>{/if}
    </div>
    {#if actions}{@render actions()}{/if}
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

  .large {
    width: 860px;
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

  .titles {
    flex: 1;
    min-width: 0;
  }

  /* At most two lines, so that a long name never eats the content (D11). */
  h2 {
    display: -webkit-box;
    margin: 0;
    overflow: hidden;
    font-size: 17px;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .subtitle {
    margin: 1px 0 0;
    overflow: hidden;
    color: var(--muted);
    font-size: 12.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* The content takes its own height, up to what the window leaves, then scrolls as a
     whole. Its basis is its content: with `flex: 1` (a 0 % basis), a webview that resolves
     the basis against the dialog's open height made it a strip of one line (FIX-27). */
  .body {
    display: flex;
    flex: 0 1 auto;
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
