<!-- An on/off switch with its label on the left; clicking the label toggles it. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    checked: boolean;
    onchange?: (checked: boolean) => void;
    disabled?: boolean;
    /** The label. */
    children: Snippet;
    /** A note under the label. */
    hint?: string;
  }

  let { checked = $bindable(), onchange, disabled = false, children, hint }: Props = $props();

  const id = $props.id();

  function toggle() {
    checked = !checked;
    onchange?.(checked);
  }
</script>

<div class="switch-row">
  <label for={id}>
    <span class="label" id="{id}-label">{@render children()}</span>
    {#if hint}<span class="hint" id="{id}-hint">{hint}</span>{/if}
  </label>
  <button
    {id}
    type="button"
    role="switch"
    class="switch"
    aria-checked={checked}
    aria-labelledby="{id}-label"
    aria-describedby={hint ? `${id}-hint` : undefined}
    {disabled}
    onclick={toggle}
  ></button>
</div>

<style>
  /* Positioned, so that a label read by screen readers only (`sr-only`) stays inside the
     row and never stretches the page around a scrolling area. */
  .switch-row {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
  }

  label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    cursor: pointer;
  }

  .label {
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
  }

  .hint {
    color: var(--muted);
    font-size: 12px;
  }

  .switch {
    position: relative;
    flex: none;
    width: 36px;
    height: 20px;
    padding: 0;
    border: 0;
    border-radius: 10px;
    background: var(--line-in);
    cursor: pointer;
    transition: background 0.15s;
  }

  .switch::after {
    content: "";
    position: absolute;
    top: 2px;
    left: 2px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: #ffffff;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.25);
    transition: transform 0.15s;
  }

  .switch[aria-checked="true"] {
    background: var(--pin);
  }

  .switch[aria-checked="true"]::after {
    transform: translateX(16px);
  }

  .switch:disabled {
    opacity: 0.45;
    cursor: default;
  }
</style>
