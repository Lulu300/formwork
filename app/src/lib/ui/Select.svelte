<!-- A drop-down list, never the native one: a select-only combobox (WAI-ARIA). The focus
     stays on the button; the arrows, Home, End, PageUp, PageDown and typed letters move in
     the list, Enter or Space chooses, Escape closes. The list scrolls beyond about six
     options, and opens upwards when there is no room below. It is placed against the
     window, so a scrolling card or dialog never clips it. Like a macOS menu, it closes when
     the page under it scrolls, and follows its trigger when the window is resized. -->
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
  import { tick } from "svelte";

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

  /** Space between the list and its trigger. */
  const GAP = 5;
  /** Space kept between the list and the window edges. */
  const EDGE = 8;

  // Keep the option the keyboard is on in view, scrolling the list only: the page under a
  // list placed against the window must not move.
  $effect(() => {
    const option = open && active >= 0 ? (list?.children[active] as HTMLElement | undefined) : undefined;
    if (!list || !option) return;
    if (option.offsetTop < list.scrollTop) list.scrollTop = option.offsetTop;
    const bottom = option.offsetTop + option.offsetHeight;
    if (bottom > list.scrollTop + list.clientHeight) list.scrollTop = bottom - list.clientHeight;
  });

  // An open list closes when the page or a dialog under it scrolls, so that it never floats
  // away from its trigger, e.g. over the top bar; it follows its trigger when the window
  // changes size.
  $effect(() => {
    if (!open) return;
    const close = (event: Event) => {
      if (event.target !== list) open = false;
    };
    window.addEventListener("scroll", close, true);
    window.addEventListener("resize", place);
    return () => {
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("resize", place);
    };
  });

  async function show(at: number) {
    if (!button) return;
    // WebKit does not focus a clicked button: the keyboard and closing on blur need it. No
    // scroll, which would close the list at once.
    button.focus({ preventScroll: true });
    active = at;
    open = true;
    await tick();
    place();
  }

  /** Puts the shown list under its trigger, or above it when there is more room there. */
  function place() {
    if (!button || !list) return;
    const trigger = button.getBoundingClientRect();
    const below = window.innerHeight - trigger.bottom - GAP - EDGE;
    const above = trigger.top - GAP - EDGE;
    upwards = below < 240 && above > below;
    const set = (name: string, px: number) => list?.style.setProperty(name, `${Math.round(px)}px`);
    set("--list-min-width", trigger.width);
    set("--list-room", upwards ? above : below);
    set("--list-top", trigger.bottom + GAP);
    set("--list-bottom", window.innerHeight - trigger.top + GAP);
    // Aligned with the trigger, moved left when it would cross the window's right edge.
    set("--list-left", Math.max(EDGE, Math.min(trigger.left, window.innerWidth - list.offsetWidth - EDGE)));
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
    if (result.open && !open) void show(result.active);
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
    else void show(selected >= 0 ? selected : enabled.indexOf(true));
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
        <span class="text" title={option.label}>{option.label}</span>
        {#if option.hint}<small title={option.hint}>{option.hint}</small>{/if}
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

  /* Placed by `place()` against the window. */
  .list {
    position: fixed;
    z-index: 60;
    top: var(--list-top);
    left: var(--list-left);
    min-width: var(--list-min-width);
    max-width: min(420px, calc(100vw - 16px));
    /* About six options, then it scrolls; less when the window has no room for them. */
    max-height: min(222px, var(--list-room));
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
    bottom: var(--list-bottom);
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
    white-space: nowrap;
    cursor: pointer;
  }

  /* One line per option: a long label or hint ends with an ellipsis, in full in its tooltip. */
  .text,
  .option small {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .text {
    flex: 0 1 auto;
  }

  .option small {
    flex: 0 10 auto;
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
    flex: none;
    margin-left: auto;
    color: var(--jade);
  }
</style>
