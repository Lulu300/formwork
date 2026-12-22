<!-- The heading of a group of rules: its name in small capitals, and a line on what its
     rules share. -->
<script lang="ts">
  let { title, hint }: { title: string; hint?: string } = $props();
</script>

<h4 class="group">{title}{#if hint}<span class="hint">{hint}</span>{/if}</h4>

<style>
  .group {
    display: flex;
    flex-wrap: wrap;
    grid-column: 1 / -1;
    align-items: baseline;
    gap: 2px 10px;
    margin: 0;
    padding: 18px 0 4px;
    border-bottom: 1px solid var(--rule);
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .hint {
    font-size: 12px;
    font-weight: 400;
    letter-spacing: normal;
    text-transform: none;
  }
</style>
