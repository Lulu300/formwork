<!-- A confirmation on a native modal <dialog>: an icon, a title, a text and two buttons.
     Escape answers no. For an action that deletes or replaces something, the focus starts
     on the way out and the action button is destructive. -->
<script lang="ts">
  import { onMount } from "svelte";

  import { t } from "$lib/i18n/current.svelte";
  import type { AlertRequest } from "./alerts.svelte";
  import Button from "./Button.svelte";
  import Icon from "./Icon.svelte";

  interface Props extends AlertRequest {
    /** Runs once, with the user's answer. */
    onanswer: (confirmed: boolean) => void;
  }

  let { title, message, confirmLabel, cancelLabel, tone = "danger", onanswer }: Props = $props();

  const id = $props.id();
  let dialog = $state<HTMLDialogElement>();
  let answered = false;

  onMount(() => dialog?.showModal());

  function reply(confirmed: boolean) {
    if (answered) return;
    answered = true;
    dialog?.close();
    onanswer(confirmed);
  }
</script>

<dialog
  bind:this={dialog}
  class="alert"
  role="alertdialog"
  aria-labelledby="{id}-title"
  aria-describedby="{id}-text"
  onclose={() => reply(false)}
>
  <div class="content">
    <span class="icon {tone}"><Icon name={tone === "danger" ? "warn" : "info"} size={20} /></span>
    <div class="text">
      <h2 id="{id}-title">{title}</h2>
      <p id="{id}-text">{message}</p>
    </div>
  </div>
  <footer>
    <!-- svelte-ignore a11y_autofocus -->
    <Button autofocus={tone === "danger"} onclick={() => reply(false)}>
      {cancelLabel ?? t("dialog.cancel")}
    </Button>
    <!-- svelte-ignore a11y_autofocus -->
    <Button
      variant={tone === "danger" ? "destructive" : "primary"}
      autofocus={tone !== "danger"}
      onclick={() => reply(true)}
    >
      {confirmLabel}
    </Button>
  </footer>
</dialog>

<style>
  .alert {
    width: 440px;
    max-width: calc(100% - 40px);
    max-height: calc(100% - 32px);
    padding: 0;
    border: 0;
    border-radius: var(--radius-dialog);
    background: var(--card);
    box-shadow: 0 0 0 1px var(--card-edge), 0 24px 60px rgba(10, 25, 18, 0.28);
    color: var(--ink);
  }

  .alert::backdrop {
    background: rgba(14, 26, 21, 0.32);
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .alert {
    box-shadow: 0 0 0 1px var(--jade-edge), 0 24px 60px rgba(0, 0, 0, 0.6);
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .alert::backdrop {
    background: rgba(0, 0, 0, 0.62);
  }

  .content {
    display: flex;
    gap: 14px;
    padding: 20px 20px 16px;
  }

  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 42px;
    height: 42px;
    border-radius: 12px;
    background: var(--jade-tint);
    color: var(--jade);
  }

  .icon.danger {
    background: var(--warn-soft);
    color: var(--warn);
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  h2 {
    margin: 2px 0 0;
    font-size: 17px;
    line-height: 1.3;
  }

  p {
    margin: 0;
    font-size: 13.5px;
    line-height: 1.5;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }

  footer {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    padding: 12px 16px 14px 20px;
    border-top: 1px solid var(--rule);
  }
</style>
