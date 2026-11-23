<!-- A file or folder: its icon, its name, its full path in monospace, and the buttons that
     act on it (e.g. "Change…"). -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import Icon from "./Icon.svelte";

  interface Props {
    /** The name shown in bold, e.g. the file name. */
    name: string;
    /** The full path, shown under the name; absent for a text such as "Next to the input". */
    path?: string;
    kind?: "file" | "folder";
    /** The buttons on the right. */
    children?: Snippet;
  }

  let { name, path, kind = "file", children }: Props = $props();
</script>

<div class="path-field">
  <div class="box">
    <span class="icon"><Icon name={kind} size={18} /></span>
    <span class="text">
      <span class="name" title={name}>{name}</span>
      {#if path}<span class="path" title={path}>{path}</span>{/if}
    </span>
  </div>
  {#if children}<div class="actions">{@render children()}</div>{/if}
</div>

<style>
  .path-field {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .box {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 11px;
    min-width: 0;
    min-height: 46px;
    padding: 5px 12px 5px 10px;
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius);
    background: var(--fld-bg);
  }

  .icon {
    display: grid;
    color: var(--jade);
  }

  .text {
    display: flex;
    flex-direction: column;
    min-width: 0;
    line-height: 1.3;
  }

  .name {
    overflow: hidden;
    color: var(--head);
    font-size: 14px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .path {
    overflow: hidden;
    color: var(--muted);
    font-family: var(--font-mono);
    font-size: 10.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .actions {
    display: flex;
    flex: none;
    gap: 8px;
  }
</style>
