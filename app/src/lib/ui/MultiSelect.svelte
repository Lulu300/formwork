<!-- A list that takes several choices: a button shows the chosen values as chips, and opens
     a popover of check boxes. Tab and Space work as on any check box, Escape closes. -->
<script lang="ts">
  import { tick } from "svelte";

  import { t } from "#lib/i18n/current.svelte.ts";
  import { toggleChoice } from "./choices";
  import Icon from "./Icon.svelte";
  import { placePopup, watchPopup } from "./popover";

  interface Props {
    options: string[];
    /** The chosen values; values that are no option stay, after the options. */
    values: string[];
    /** Runs with the new chosen values (`toggleChoice`). */
    onchange: (values: string[]) => void;
    /** The id of the button, for a `<label for>`. */
    id?: string;
  }

  let { options, values, onchange, id }: Props = $props();

  const listId = $props.id();
  let open = $state(false);
  let root = $state<HTMLDivElement>();
  let button = $state<HTMLButtonElement>();
  let popup = $state<HTMLDivElement>();
  let upwards = $state(false);

  /** Puts the list against the window under the button, so that no card clips it. */
  function place() {
    if (button && popup) upwards = placePopup(button, popup);
  }

  $effect(() => {
    if (open) return watchPopup(() => (open = false), place, () => popup);
  });

  async function toggle() {
    open = !open;
    await tick();
    place();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key !== "Escape" || !open) return;
    event.preventDefault();
    event.stopPropagation();
    open = false;
    button?.focus();
  }

  function onfocusout(event: FocusEvent) {
    const next = event.relatedTarget as Node | null;
    if (next && !root?.contains(next)) open = false;
  }
</script>

<!-- Escape closes the list from any of its check boxes; the keyboard acts on the check boxes. -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="multi" bind:this={root} {onkeydown} onfocusout={onfocusout}>
  <button
    bind:this={button}
    {id}
    type="button"
    class="trigger"
    aria-haspopup="true"
    aria-expanded={open}
    aria-controls={listId}
    onclick={toggle}
  >
    <span class="chips">
      {#each values as value (value)}<span class="chip">{value}</span>{:else}<span class="none">—</span>{/each}
    </span>
    <span class="chevron"><Icon name="chevron" size={12} /></span>
  </button>
  {#if open}
    <div bind:this={popup} class="list" class:upwards id={listId} role="group" aria-label={t("form.chooseSeveral")}>
      {#each [...options, ...values.filter((value) => !options.includes(value))] as option (option)}
        <label class="option">
          <input type="checkbox" checked={values.includes(option)} onchange={() => onchange(toggleChoice(options, values, option))} />
          <span class="text" title={option}>{option}</span>
        </label>
      {/each}
    </div>
  {/if}
</div>

<style>
  .multi {
    min-width: 0;
  }

  .trigger {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    min-height: 36px;
    padding: 4px 10px 4px 8px;
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius);
    background: var(--fld-bg);
    color: var(--head);
    font-size: 14px;
    text-align: left;
    cursor: pointer;
  }

  .trigger:hover {
    border-color: var(--fld-hot);
  }

  .trigger:focus-visible,
  .trigger[aria-expanded="true"] {
    outline: none;
    border-color: var(--jade);
    box-shadow: 0 0 0 3px var(--jade-soft);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    min-width: 0;
  }

  .chip {
    max-width: 100%;
    padding: 2px 8px;
    overflow: hidden;
    border-radius: 999px;
    background: var(--jade-soft);
    color: var(--head);
    font-size: 12.5px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .none {
    padding-left: 4px;
    color: var(--muted);
  }

  .chevron {
    display: grid;
    flex: none;
    color: var(--jade);
  }

  .list {
    position: fixed;
    z-index: 60;
    top: var(--list-top);
    left: var(--list-left);
    min-width: var(--list-min-width);
    max-width: min(420px, calc(100vw - 16px));
    max-height: min(240px, var(--list-room));
    padding: 5px;
    overflow-y: auto;
    border-radius: 10px;
    background: var(--menu-bg);
    box-shadow: var(--shadow-menu);
  }

  .list.upwards {
    top: auto;
    bottom: var(--list-bottom);
  }

  .option {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 34px;
    padding: 6px 10px;
    border-radius: 6px;
    color: var(--ink);
    font-size: 13.5px;
    cursor: pointer;
  }

  .option:hover,
  .option:has(input:focus-visible) {
    background: var(--menu-hover);
  }

  .text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
