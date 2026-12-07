<!-- Where files are dropped: a jade dashed area in light, a thin jade edge in the dark
     themes, highlighted while a file is dragged over the window. The files themselves come
     through Tauri's drop events, which the screen listens to. A compact zone is one row
     (its buttons go under the texts when narrow), e.g. above a folder on the home page; a
     large one is the start of a new profile, with a note under its buttons. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import Icon from "./Icon.svelte";

  interface Props {
    /** A file is dragged over the window and would be taken. */
    dragging: boolean;
    title: string;
    hint?: string;
    /** The buttons, e.g. "Choose a file…". */
    children?: Snippet;
    /** One row: the icon, the texts, then the buttons on the right. */
    compact?: boolean;
    /** More room around a larger title: the first step of a screen. */
    large?: boolean;
    /** A line under the buttons. */
    note?: Snippet;
  }

  let { dragging, title, hint, children, compact = false, large = false, note }: Props = $props();
</script>

<div class="drop-zone" class:dragging class:compact class:large>
  <span class="icon"><Icon name="file" size={22} /></span>
  <div class="texts">
    <p class="title">{title}</p>
    {#if hint}<p class="hint">{hint}</p>{/if}
  </div>
  {#if children}<div class="actions">{@render children()}</div>{/if}
  {#if note}<p class="note">{@render note()}</p>{/if}
</div>

<style>
  .drop-zone {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 22px 18px;
    border: 1.5px dashed var(--dz-edge);
    border-radius: var(--radius-card);
    background: var(--dz-bg);
    text-align: center;
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .drop-zone {
    border: 0;
    box-shadow: inset 0 0 0 1px var(--jade-edge);
  }

  .dragging,
  :global(:is([data-theme="dark"], [data-theme="oled"])) .dragging {
    border-style: solid;
    background: var(--jade-soft);
    box-shadow: inset 0 0 0 1.5px var(--jade);
  }

  .icon {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    border-radius: 12px;
    background: var(--dz-ic);
    color: var(--jade);
  }

  .texts {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-width: 0;
  }

  p {
    margin: 0;
  }

  /* The buttons go under the texts when the row is too narrow for both. */
  .compact {
    flex-direction: row;
    flex-wrap: wrap;
    gap: 10px 14px;
    padding: 12px 14px;
    text-align: left;
  }

  .compact .icon {
    width: 36px;
    height: 36px;
    border-radius: 9px;
  }

  .compact .texts {
    flex: 1 1 260px;
    gap: 2px;
  }

  .compact .hint {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .compact .actions {
    margin-top: 0;
    margin-left: auto;
  }

  .title {
    color: var(--head);
    font-size: 15px;
    font-weight: 600;
  }

  .large {
    gap: 10px;
    padding: 44px 24px 36px;
  }

  .large .title {
    font-size: 17px;
  }

  .large .actions {
    margin-top: 6px;
  }

  .note {
    color: var(--muted);
    font-size: 12px;
  }

  .hint {
    color: var(--muted);
    font-size: 12.5px;
  }

  .actions {
    display: flex;
    gap: 8px;
    margin-top: 4px;
  }
</style>
