<!-- A drop-down list, never the native one: a select-only combobox (WAI-ARIA). The focus
     stays on the button; the arrows, Home, End, PageUp, PageDown and typed letters move in
     the list, Enter or Space chooses, Escape closes. The list scrolls beyond about six
     options, and opens upwards when there is no room below. -->
<script lang="ts" module>
  /** An option of a `Select`. */
  export interface SelectOption {
    value: string;
    label: string;
    /** A short note after the label, e.g. "(not found)". */
    hint?: string;
    disabled?: boolean;
  }
</script>

<script lang="ts">
  import Icon from "./Icon.svelte";
  import { listKey, typeahead } from "./listbox";

  interface Props {
    options: SelectOption[];
    /** The value of the chosen option. */
    value: string;
    /** Runs when the user chooses another option. */
    onchange?: (value: string) => void;
    /** The id of the button, for a `<label for>`. */
    id?: string;
    /** The id of the element that names the list, when no `<label for>` does. */
    labelledby?: string;
    disabled?: boolean;
  }

  let { options, value = $bindable(), onchange, id, labelledby, disabled = false }: Props = $props();

  const listId = $props.id();
  let open = $state(false);
  let active = $state(-1);
  let upwards = $state(false);
  let button = $state<HTMLButtonElement>();
  let list = $state<HTMLUListElement>();
  let typed = "";
  let typedAt = 0;

  const selected = $derived(options.findIndex((option) => option.value === value));
  const enabled = $derived(options.map((option) => !option.disabled));
  const shown = $derived(options[selected]);

  // Keep the option the keyboard is on in view.
  $effect(() => {
    if (open && active >= 0) list?.children[active]?.scrollIntoView({ block: "nearest" });
  });

  function show(at: number) {
    if (!button) return;
    // WebKit does not focus a clicked button: the keyboard and closing on blur need it.
    button.focus();
    const room = window.innerHeight - button.getBoundingClientRect().bottom;
    upwards = room < 240 && button.getBoundingClientRect().top > room;
    active = at;
    open = true;
  }

  function choose(index: number) {
    open = false;
    const option = options[index];
    if (!option || option.disabled || option.value === value) return;
    value = option.value;
    onchange?.(option.value);
  }

  function onkeydown(event: KeyboardEvent) {
    if (disabled) return;
    const result = listKey({ open, active }, event.key, enabled, selected);
    if (result.handled) event.preventDefault();
    if (result.open && !open) show(result.active);
    else {
      open = result.open;
      active = result.active;
    }
    if (result.choose !== undefined) choose(result.choose);
    if (result.handled || event.key.length !== 1 || event.metaKey || event.ctrlKey) return;

    // A typed letter moves to the option it starts, within half a second of the last one.
    const now = Date.now();
    typed = now - typedAt < 500 ? typed + event.key : event.key;
    typedAt = now;
    const found = typeahead(
      options.map((option) => option.label),
      typed,
      open ? active : selected,
      enabled,
    );
    if (found === null) return;
    event.preventDefault();
    if (open) active = found;
    else choose(found);
  }

  function toggle() {
    if (open) open = false;
    else show(selected >= 0 ? selected : enabled.indexOf(true));
  }

  function onfocusout(event: FocusEvent) {
    const next = event.relatedTarget as Node | null;
    if (!next || !event.currentTarget || !(event.currentTarget as HTMLElement).contains(next)) {
      open = false;
    }
  }
</script>

<div class="select" onfocusout={onfocusout}>
  <button
    bind:this={button}
    {id}
    type="button"
    role="combobox"
    class="trigger"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-controls={listId}
    aria-labelledby={labelledby ? `${labelledby} ${id ?? ""}`.trim() : undefined}
    aria-activedescendant={open && active >= 0 ? `${listId}-${active}` : undefined}
    {disabled}
    onclick={toggle}
    {onkeydown}
  >
    <span class="label">{shown?.label ?? ""}</span>
    <span class="chevron"><Icon name="chevron" size={12} /></span>
  </button>
  <ul bind:this={list} id={listId} role="listbox" class="list" class:upwards hidden={!open} tabindex="-1">
    {#each options as option, index (option.value)}
      <!-- The keyboard acts through the button, which keeps the focus. -->
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <li
        id="{listId}-{index}"
        role="option"
        class="option"
        class:active={index === active}
        aria-selected={index === selected}
        aria-disabled={option.disabled || undefined}
        onpointerdown={(event) => event.preventDefault()}
        onpointermove={() => {
          if (!option.disabled) active = index;
        }}
        onclick={() => choose(index)}
      >
        <span>{option.label}</span>
        {#if option.hint}<small>{option.hint}</small>{/if}
        {#if index === selected}<span class="tick"><Icon name="check" size={13} /></span>{/if}
      </li>
    {/each}
  </ul>
</div>

<style>
  .select {
    position: relative;
    min-width: 0;
  }

  .trigger {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    width: 100%;
    height: 36px;
    padding: 0 10px 0 12px;
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius);
    background: var(--fld-bg);
    color: var(--head);
    font-size: 14px;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
  }

  .trigger:hover:not(:disabled) {
    border-color: var(--fld-hot);
  }

  .trigger:focus-visible,
  .trigger[aria-expanded="true"] {
    outline: none;
    border-color: var(--jade);
    box-shadow: 0 0 0 3px var(--jade-soft);
  }

  .trigger:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .chevron {
    display: grid;
    color: var(--jade);
  }

  .list {
    position: absolute;
    z-index: 60;
    top: calc(100% + 5px);
    left: 0;
    min-width: 100%;
    max-width: min(420px, 90vw);
    /* About six options, then it scrolls. */
    max-height: 222px;
    margin: 0;
    padding: 5px;
    overflow-y: auto;
    border-radius: 10px;
    background: var(--menu-bg);
    box-shadow: var(--shadow-menu);
    list-style: none;
  }

  .list.upwards {
    top: auto;
    bottom: calc(100% + 5px);
  }

  .list[hidden] {
    display: none;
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

  .option.active {
    background: var(--menu-hover);
  }

  .option[aria-selected="true"] {
    color: var(--title);
    font-weight: 600;
  }

  .option[aria-disabled="true"] {
    opacity: 0.45;
    cursor: default;
  }

  .option small {
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 400;
  }

  .tick {
    display: grid;
    margin-left: auto;
    color: var(--jade);
  }
</style>
