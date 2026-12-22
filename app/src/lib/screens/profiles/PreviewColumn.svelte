<!-- The frame of the editor's preview column, for the Word template and for the theme: its
     heading, with the Word / Theme switch beside it, above what the column shows. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** Names the column for screen readers. */
    label: string;
    title: string;
    /** The Word / Theme switch, beside the heading. */
    switcher?: Snippet;
    children: Snippet;
  }

  let { label, title, switcher, children }: Props = $props();
</script>

<aside aria-label={label}>
  <div class="head">
    <h3>{title}</h3>
    {@render switcher?.()}
  </div>
  {@render children()}
</aside>

<style>
  aside {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 10px;
    min-height: 0;
    padding: 12px;
    overflow: auto;
    border-radius: var(--radius-card);
    background: var(--card);
    box-shadow: var(--shadow-card);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 8px;
  }

  h3 {
    margin: 0;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
</style>
