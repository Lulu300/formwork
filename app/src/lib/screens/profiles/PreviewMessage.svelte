<!-- What the editor's preview column says when it has no page to show: that the preview is
     being made, with a spinner, or why there is none, in a dashed box with an icon. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import Icon from "$lib/ui/Icon.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";

  interface Props {
    title: string;
    /** The icon of a column without a preview; without it, the preview is being made. */
    icon?: "file" | "warn";
    /** Buttons and explanations, under the title. */
    children?: Snippet;
  }

  let { title, icon, children }: Props = $props();
</script>

<div class="message" class:empty={icon}>
  {#if icon}<Icon name={icon} size={icon === "file" ? 26 : 22} />{:else}<Spinner label={title} size="large" />{/if}
  <strong>{title}</strong>
  {@render children?.()}
</div>

<style>
  .message {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 180px;
    padding: 14px;
    text-align: center;
  }

  .empty {
    border: 1.5px dashed var(--line-in);
    border-radius: var(--radius);
    color: var(--muted);
  }

  strong {
    color: var(--head);
    font-size: 13px;
    font-weight: 600;
  }

  .message :global(p) {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
    overflow-wrap: anywhere;
  }
</style>
