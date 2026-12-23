<!-- The message (toast) shown, at the bottom right, with its optional actions and ✕.
     Screen readers hear each new message. Lives once in the shell. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import Icon from "./Icon.svelte";
  import IconButton from "./IconButton.svelte";
  import { dismissToast, toasts } from "./toasts.svelte";

  const toast = $derived(toasts.current);
</script>

<div class="toasts" role="status" aria-live="polite">
  {#if toast}
    {#key toast.id}
      <div class="toast" class:error={toast.tone === "error"}>
        <span class="icon"><Icon name={toast.tone === "error" ? "warn" : "done"} size={15} /></span>
        <div class="text">
          <p>{toast.message}</p>
          {#if toast.detail}<p class="detail">{toast.detail}</p>{/if}
        </div>
        {#each toast.actions ?? [] as action (action.label)}
          <button
            type="button"
            class="action"
            onclick={() => {
              dismissToast();
              action.run();
            }}
          >
            {action.label}
          </button>
        {/each}
        <IconButton icon="close" size="small" label={t("dialog.close")} onclick={dismissToast} />
      </div>
    {/key}
  {/if}
</div>

<style>
  .toasts {
    position: fixed;
    right: 18px;
    bottom: 18px;
    z-index: 70;
    width: 460px;
    max-width: calc(100% - 36px);
    pointer-events: none;
  }

  .toast {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 10px 10px 12px;
    border-radius: 12px;
    background: var(--card);
    box-shadow: 0 0 0 1px var(--card-edge), 0 10px 28px rgba(10, 25, 18, 0.16);
    pointer-events: auto;
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .toast {
    box-shadow: 0 0 0 1px var(--jade-edge), 0 12px 30px rgba(0, 0, 0, 0.55);
  }

  .icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: var(--jade-tint);
    color: var(--jade);
  }

  .error .icon {
    background: var(--warn-soft);
    color: var(--warn);
  }

  .text {
    flex: 1;
    min-width: 0;
  }

  p {
    margin: 0;
    color: var(--head);
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  .detail {
    margin-top: 1px;
    color: var(--muted);
    font-size: 11.5px;
  }

  .action {
    flex: none;
    padding: 0;
    border: 0;
    background: none;
    color: var(--link);
    font-size: 12.5px;
    font-weight: 600;
    text-decoration: underline;
    text-decoration-color: var(--line-in);
    text-underline-offset: 3px;
    white-space: nowrap;
    cursor: pointer;
  }
</style>
