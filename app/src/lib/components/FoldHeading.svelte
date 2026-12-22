<!-- The heading of a group of profiles, which folds and unfolds the group: a chevron, the
     name of the group and how many it holds. -->
<script lang="ts">
  import Icon from "$lib/ui/Icon.svelte";

  interface Props {
    name: string;
    count: number;
    folded: boolean;
    ontoggle: () => void;
    /** A note after the button. */
    note?: string;
  }

  let { name, count, folded, ontoggle, note }: Props = $props();
</script>

<h3>
  <button type="button" aria-expanded={!folded} onclick={ontoggle}>
    <span class="chevron" class:closed={folded}><Icon name="chevron" size={14} /></span>
    {name}
    <span class="count">{count}</span>
  </button>
  {#if note}<span class="note">{note}</span>{/if}
</h3>

<style>
  h3 {
    margin: 0 0 10px;
    font-size: 14px;
    font-weight: 500;
  }

  button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 0;
    border: 0;
    background: none;
    color: var(--head);
    cursor: pointer;
  }

  .chevron {
    display: inline-flex;
    transition: transform 0.12s;
  }

  .chevron.closed {
    transform: rotate(-90deg);
  }

  .count {
    color: var(--muted);
    font-size: var(--fold-count, 12px);
  }

  .note {
    margin-left: 12px;
    color: var(--muted);
    font-size: 12px;
    font-weight: 400;
  }
</style>
