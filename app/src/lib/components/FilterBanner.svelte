<!-- The line at the top of a profile list that a filter narrows: what the list shows, and the
     way back to every profile. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import LinkButton from "$lib/screens/settings/LinkButton.svelte";
  import Icon from "$lib/ui/Icon.svelte";

  interface Props {
    icon: "building" | "info";
    /** What the list shows; a `<b>` in it takes the title colour. */
    children: Snippet;
    /** The label of the way back. */
    back: string;
    onback: () => void;
  }

  let { icon, children, back, onback }: Props = $props();
</script>

<div class="banner" role="status">
  <Icon name={icon} size={15} />
  <span class="text">{@render children()}</span>
  <LinkButton onclick={onback}>{back}</LinkButton>
</div>

<style>
  .banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 9px 12px;
    border-radius: 9px;
    background: var(--stage);
    box-shadow: inset 0 0 0 1px var(--rule);
    color: var(--ink);
    font-size: 12.5px;
  }

  .banner > :global(svg) {
    color: var(--jade);
  }

  /* The focus ring is as tall as the line of text beside it. */
  .banner > :global(button) {
    line-height: inherit;
  }

  .text {
    margin-right: auto;
  }

  .text :global(b) {
    color: var(--title);
  }
</style>
