<!-- A radio button drawn as a full-width row: a name, a note under it and an optional
     state on the right, e.g. a PDF engine and "Found · 16.89". Rows with the same `name`
     form one group. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    name: string;
    checked: boolean;
    onselect: () => void;
    disabled?: boolean;
    /** The option's name. */
    label: string;
    hint: string;
    /** Shown on the right, e.g. a badge. */
    children?: Snippet;
  }

  let { name, checked, onselect, disabled = false, label, hint, children }: Props = $props();
</script>

<label class="row" class:checked class:disabled>
  <input type="radio" {name} {checked} {disabled} onchange={onselect} />
  <span class="text">
    <span class="name">{label}</span>
    <span class="hint">{hint}</span>
  </span>
  {#if children}{@render children()}{/if}
</label>

<style>
  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 10px;
    box-shadow: inset 0 0 0 1px var(--fld-edge);
    cursor: pointer;
  }

  .row:hover:not(.disabled) {
    background: var(--hover);
  }

  .checked,
  .checked:hover:not(.disabled) {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1.5px var(--jade);
  }

  .disabled {
    cursor: default;
  }

  .text {
    display: flex;
    flex: 1;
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
  }
</style>
