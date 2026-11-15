<!-- A card on the stage: a section with a heading, an optional step number ("01") and
     actions on the right of the heading. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** The heading; a card without one is a plain panel. */
    title?: string;
    /** Number shown before the heading, e.g. "01". */
    step?: string;
    /** A short note after the heading. */
    note?: string;
    /** Controls on the right of the heading. */
    actions?: Snippet;
    children: Snippet;
  }

  let { title, step, note, actions, children }: Props = $props();

  const id = $props.id();
</script>

<section class="card" aria-labelledby={title ? `${id}-title` : undefined}>
  {#if title}
    <header>
      <h2 id="{id}-title">
        {#if step}<span class="step">{step}</span>{/if}
        {title}
      </h2>
      {#if note}<span class="note">{note}</span>{/if}
      {#if actions}<div class="actions">{@render actions()}</div>{/if}
    </header>
  {/if}
  {@render children()}
</section>

<style>
  .card {
    min-width: 0;
    padding: 15px 20px 18px;
    border-radius: var(--radius-card);
    background: var(--card);
    box-shadow: var(--shadow-card);
  }

  header {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 10px;
    margin-bottom: 12px;
  }

  h2 {
    display: flex;
    align-items: baseline;
    gap: 9px;
    margin: 0;
    font-size: 14.5px;
  }

  .step {
    color: var(--jade);
    font-size: 12.5px;
    font-variant-numeric: tabular-nums;
  }

  .note {
    color: var(--muted);
    font-size: 12px;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-left: auto;
  }
</style>
