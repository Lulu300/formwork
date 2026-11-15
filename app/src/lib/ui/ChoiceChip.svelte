<!-- A check box drawn as a chip, e.g. the output formats Word and PDF. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    checked: boolean;
    onchange?: (checked: boolean) => void;
    disabled?: boolean;
    children: Snippet;
  }

  let { checked = $bindable(), onchange, disabled = false, children }: Props = $props();
</script>

<label class="chip" class:checked class:disabled>
  <input
    type="checkbox"
    bind:checked
    {disabled}
    onchange={(event) => onchange?.(event.currentTarget.checked)}
  />
  <span>{@render children()}</span>
</label>

<style>
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 32px;
    padding: 0 11px 0 9px;
    border-radius: 7px;
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--rule);
    color: var(--ink);
    font-size: 13px;
    cursor: pointer;
  }

  .checked {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--head);
  }

  .disabled {
    cursor: default;
  }

  /* The last checked chip cannot be unchecked; it still reads as chosen. */
  .disabled input {
    opacity: 1;
  }
</style>
