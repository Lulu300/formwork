<!-- The buttons at the foot of a Settings card, under a rule, with an action at the far
     end, e.g. "Reset…". -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    children: Snippet;
    /** The action at the far end. */
    end?: Snippet;
  }

  let { children, end }: Props = $props();
</script>

<div class="bar">
  {@render children()}
  {#if end}<span class="end">{@render end()}</span>{/if}
</div>

<style>
  .bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
    padding-top: 10px;
    border-top: 1px solid var(--rule);
  }

  .end {
    margin-left: auto;
  }
</style>
