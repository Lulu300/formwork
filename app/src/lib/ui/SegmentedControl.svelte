<!-- A choice of a few options side by side (a radio group): one Tab stop, the arrow keys
     move and choose. A control can sit between the first two options, e.g. the link of
     Typographie's Word | Thème; joined, the options read as one selected block, with only
     that control to act on. -->
<script lang="ts" generics="T extends string | number">
  import type { Snippet } from "svelte";

  interface Props {
    options: { value: T; label: string }[];
    value: T;
    onchange?: (value: T) => void;
    /** Names the group for screen readers. */
    label?: string;
    /** The id of the element that names the group, instead of `label`. */
    labelledby?: string;
    /** A control between the first and the second option. */
    between?: Snippet;
    /** Every option shows as selected, as one block that cannot be chosen from. */
    joined?: boolean;
  }

  let { options, value = $bindable(), onchange, label, labelledby, between, joined = false }: Props = $props();

  let buttons = $state<HTMLButtonElement[]>([]);

  function pick(index: number) {
    const next = options[index].value;
    buttons[index]?.focus();
    if (next === value) return;
    value = next;
    onchange?.(next);
  }

  function onkeydown(event: KeyboardEvent, index: number) {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    const target = event.key === "Home" ? 0 : event.key === "End" ? options.length - 1 : null;
    if (!step && target === null) return;
    event.preventDefault();
    pick(target ?? (index + (step ?? 0) + options.length) % options.length);
  }
</script>

{#if joined}
  <div class="segmented" role="group" aria-label={label} aria-labelledby={labelledby}>
    <span class="joined">
      {#each options as option, index (option.value)}
        {#if index === 1}<span class="between">{@render between?.()}</span>{/if}
        {option.label}
      {/each}
    </span>
  </div>
{:else}
<div class="segmented" role="radiogroup" aria-label={label} aria-labelledby={labelledby}>
  {#each options as option, index (option.value)}
    {#if index === 1 && between}<span class="between">{@render between()}</span>{/if}
    <button
      bind:this={buttons[index]}
      type="button"
      role="radio"
      aria-checked={option.value === value}
      tabindex={option.value === value ? 0 : -1}
      onclick={() => pick(index)}
      onkeydown={(event) => onkeydown(event, index)}
    >
      {option.label}
    </button>
  {/each}
</div>
{/if}

<style>
  .segmented {
    display: inline-flex;
    flex: none;
    height: 34px;
    padding: 2px;
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius);
    background: var(--fld-bg);
  }

  button {
    height: 28px;
    padding: 0 12px;
    border: 0;
    border-radius: var(--radius-sm);
    background: transparent;
    color: var(--muted);
    font-size: 12.5px;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
  }

  button:hover {
    color: var(--head);
  }

  button[aria-checked="true"],
  .joined {
    background: var(--jade-soft);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--title);
  }

  .joined {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 12px;
    border-radius: var(--radius-sm);
    font-size: 12.5px;
    font-weight: 600;
    white-space: nowrap;
  }

  .between {
    display: flex;
    align-items: center;
    margin: 0 4px;
  }

  .joined .between {
    margin: 0;
  }

  .joined .between :global(.icon-button) {
    background: color-mix(in srgb, var(--jade) 14%, transparent);
    color: var(--jade);
  }
</style>
