<!-- A drop-down list, never the native one: a select-only combobox (WAI-ARIA). The focus
     stays on the button; the arrows, Home, End, PageUp, PageDown and typed letters move in
     the list, Enter or Space chooses, Escape closes. The list scrolls beyond about six
     options, and opens upwards when there is no room below. It is placed against the
     window, so a scrolling card or dialog never clips it. Like a macOS menu, it closes when
     the page under it scrolls, and follows its trigger when the window is resized. An
     optional header sits above the options, e.g. a filter, and an optional tail ends each
     option and the trigger, e.g. a chip. -->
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
  import { type Snippet, tick } from "svelte";

  import Icon from "./Icon.svelte";
  import { listKey, ROW_HEIGHT, typeahead, WINDOW_AFTER, windowRange } from "./listbox";
  import { placePopup, watchPopup } from "./popover";

  interface Props {
    options: SelectOption[];
    /** The value of the chosen option. */
    value: string;
    /** Runs when the user chooses another option. */
    onchange?: (value: string) => void;
    /** Runs when the list opens, e.g. to read a long list only now. */
    onopen?: () => void;
    /** The id of the button, for a `<label for>`. */
    id?: string;
    /** The id of the element that names the list, when no `<label for>` does. */
    labelledby?: string;
    disabled?: boolean;
    /** Shown above the options while the list is open, e.g. a filter. */
    header?: Snippet;
    /** Shown at the end of each option and of the trigger, e.g. a chip. */
    tail?: Snippet<[SelectOption]>;
  }

  let { options, value = $bindable(), onchange, onopen, id, labelledby, disabled = false, header, tail }: Props = $props();

  const listId = $props.id();
  let open = $state(false);
  let active = $state(-1);
  let upwards = $state(false);
  let button = $state<HTMLButtonElement>();
  let popup = $state<HTMLDivElement>();
  let list = $state<HTMLUListElement>();
  let scrollTop = $state(0);
  let typed = "";
  let typedAt = 0;

  const selected = $derived(options.findIndex((option) => option.value === value));
  const enabled = $derived(options.map((option) => !option.disabled));
  const shown = $derived(options[selected]);
  // A long list (the fonts of a computer) draws about 25 rows between two spacers.
  const windowed = $derived(options.length > WINDOW_AFTER);
  const range = $derived(windowRange(options.length, scrollTop));
  const rows = $derived(options.slice(range.start, range.end));

  // Keep the option the keyboard is on in view, scrolling the list only: the page under a
  // list placed against the window must not move.
  $effect(() => {
    if (!open || !list || active < 0) return;
    const top = windowed ? active * ROW_HEIGHT : (list.children[active] as HTMLElement | undefined)?.offsetTop;
    if (top === undefined) return;
    const height = windowed ? ROW_HEIGHT : (list.children[active] as HTMLElement).offsetHeight;
    if (top < list.scrollTop) list.scrollTop = top;
    const bottom = top + height;
    if (bottom > list.scrollTop + list.clientHeight) list.scrollTop = bottom - list.clientHeight;
  });

  // An open list closes when the page or a dialog under it scrolls, so that it never floats
  // away from its trigger, e.g. over the top bar; it follows its trigger when the window
  // changes size.
  $effect(() => {
    if (open) return watchPopup(() => (open = false), place, () => list);
  });

  async function show(at: number) {
    if (!button) return;
    // WebKit does not focus a clicked button: the keyboard and closing on blur need it. No
    // scroll, which would close the list at once.
    button.focus({ preventScroll: true });
    active = at;
    scrollTop = windowed ? Math.max(0, at) * ROW_HEIGHT : 0;
    open = true;
    onopen?.();
    await tick();
    place();
  }

  /** Puts the shown list under its trigger, or above it when there is more room there. */
  function place() {
    if (button && popup) upwards = placePopup(button, popup);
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
    {#if tail && shown}<span class="tail">{@render tail(shown)}</span>{/if}
    <span class="chevron"><Icon name="chevron" size={12} /></span>
  </button>
  {#if open}
    <div bind:this={popup} class="list" class:upwards>
      {#if header}<div class="head">{@render header()}</div>{/if}
      <ul
        bind:this={list}
        id={listId}
        role="listbox"
        class="options"
        class:windowed
        tabindex="-1"
        onscroll={windowed ? () => (scrollTop = list?.scrollTop ?? 0) : undefined}
      >
        {#if range.start > 0}<li role="presentation" aria-hidden="true" style:height="{range.start * ROW_HEIGHT}px"></li>{/if}
        {#each rows as option, row (option.value)}
          {@const index = range.start + row}
          <!-- The keyboard acts through the button, which keeps the focus. -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <li
            id="{listId}-{index}"
            role="option"
            class="option"
            class:active={index === active}
            aria-selected={index === selected}
            aria-disabled={option.disabled || undefined}
            aria-setsize={windowed ? options.length : undefined}
            aria-posinset={windowed ? index + 1 : undefined}
            onpointerdown={(event) => event.preventDefault()}
            onpointermove={() => {
              if (!option.disabled) active = index;
            }}
            onclick={() => choose(index)}
          >
            <span class="text" title={option.label}>{option.label}</span>
            {#if option.hint}<small title={option.hint}>{option.hint}</small>{/if}
            {#if tail}<span class="tail">{@render tail(option)}</span>{/if}
            {#if index === selected}<span class="tick"><Icon name="check" size={13} /></span>{/if}
          </li>
        {/each}
        {#if range.end < options.length}<li role="presentation" aria-hidden="true" style:height="{(options.length - range.end) * ROW_HEIGHT}px"></li>{/if}
      </ul>
    </div>
  {/if}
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
    display: flex;
    flex-direction: column;
    min-width: var(--list-min-width);
    max-width: min(420px, calc(100vw - 16px));
    /* About six options, then it scrolls; less when the window has no room for them. */
    max-height: min(222px, var(--list-room));
    padding: 5px;
    border-radius: 10px;
    background: var(--menu-bg);
    box-shadow: var(--shadow-menu);
  }

  /* A header leaves the options their six rows. */
  .list:has(.head) {
    max-height: min(270px, var(--list-room));
  }

  .head {
    flex: none;
    padding: 3px 5px 8px;
    border-bottom: 1px solid var(--rule);
    margin-bottom: 5px;
  }

  .options {
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
  }

  /* A windowed list needs rows of one height. */
  .windowed .option {
    box-sizing: border-box;
    height: 34px;
  }

  .tail {
    display: flex;
    flex: none;
  }

  .option .tail,
  .trigger .tail {
    margin-left: auto;
  }

  .tail + .tick {
    margin-left: 0;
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
