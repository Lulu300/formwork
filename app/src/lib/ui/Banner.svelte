<!-- A message inside a screen: an error the user must see, a warning, or a note. Errors
     are announced at once; the others when the screen reader is free. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import Icon from "./Icon.svelte";

  interface Props {
    tone?: "info" | "warn" | "error";
    /** The text; line breaks are kept. */
    children: Snippet;
    /** A button on the right, e.g. "Retry". */
    action?: Snippet;
  }

  let { tone = "info", children, action }: Props = $props();
</script>

<div class="banner {tone}" role={tone === "error" ? "alert" : "status"}>
  <span class="icon"><Icon name={tone === "info" ? "info" : "warn"} size={15} /></span>
  <div class="text">{@render children()}</div>
  {#if action}{@render action()}{/if}
</div>

<style>
  .banner {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--ink);
    font-size: 13px;
  }

  .warn,
  .error {
    background: var(--warn-soft);
    box-shadow: none;
  }

  .icon {
    display: grid;
    padding-top: 1px;
    color: var(--jade);
  }

  .warn .icon,
  .error .icon {
    color: var(--warn);
  }

  .text {
    flex: 1;
    min-width: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
