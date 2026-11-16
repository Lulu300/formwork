<!-- One line of a Settings card: the name of the setting and a note on the left, its
     control on the right. Without a name, the control takes the whole line (e.g. a
     switch, which carries its own label). Lines are separated by a rule. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** The name of the setting. */
    label?: string;
    /** A note under the name. */
    hint?: string;
    /** The control; it receives the id of the name, for `aria-labelledby`. */
    children: Snippet<[string]>;
  }

  let { label, hint, children }: Props = $props();

  const id = $props.id();
</script>

<div class="row" class:plain={!label}>
  {#if label}
    <div class="text">
      <span class="name" id="{id}-label">{label}</span>
      {#if hint}<span class="hint">{hint}</span>{/if}
    </div>
    <div class="control">{@render children(`${id}-label`)}</div>
  {:else}
    {@render children(`${id}-label`)}
  {/if}
</div>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 16px;
    min-height: 46px;
    padding: 7px 0;
    border-top: 1px solid var(--rule);
  }

  /* No rule above the first line, under the card heading. */
  .row:first-child,
  :global(header) + .row {
    border-top: 0;
  }

  .plain {
    display: block;
  }

  .text {
    display: flex;
    flex: 1 1 220px;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .name {
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
  }

  .hint {
    color: var(--muted);
    font-size: 12px;
    line-height: 1.35;
  }

  .control {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    max-width: 100%;
  }
</style>
