<!-- A choice of a few options side by side (a radio group): one Tab stop, the arrow keys
     move and choose. -->
<script lang="ts" generics="T extends string | number">
  interface Props {
    options: { value: T; label: string }[];
    value: T;
    onchange?: (value: T) => void;
    /** Names the group for screen readers. */
    label?: string;
    /** The id of the element that names the group, instead of `label`. */
    labelledby?: string;
  }

  let { options, value = $bindable(), onchange, label, labelledby }: Props = $props();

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

<div class="segmented" role="radiogroup" aria-label={label} aria-labelledby={labelledby}>
  {#each options as option, index (option.value)}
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

  button[aria-checked="true"] {
    background: var(--jade-soft);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--title);
  }
</style>
