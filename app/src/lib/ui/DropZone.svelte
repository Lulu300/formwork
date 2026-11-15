<!-- Where files are dropped: a jade dashed area in light, a thin jade edge in the dark
     themes, highlighted while a file is dragged over the window. The files themselves come
     through Tauri's drop events, which the screen listens to. -->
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
  }

  let { dragging, title, hint, children }: Props = $props();
</script>

<div class="drop-zone" class:dragging>
  <span class="icon"><Icon name="file" size={22} /></span>
  <p class="title">{title}</p>
  {#if hint}<p class="hint">{hint}</p>{/if}
  {#if children}<div class="actions">{@render children()}</div>{/if}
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

  p {
    margin: 0;
  }

  .title {
    color: var(--head);
    font-size: 15px;
    font-weight: 600;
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
