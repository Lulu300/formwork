<!-- A menu opened by a button (WAI-ARIA menu button): actions, or a choice among `checked`
     items. The focus moves into the menu, to the chosen item if there is one: the arrows, Home
     and End move, Enter or Space runs the item, Escape closes and brings the focus back to the
     button. -->
<script lang="ts" module>
  /** An item of a `Menu`: an action, or an option of a choice. */
  export interface MenuItem {
    label: string;
    /** A short note on the right of the label. */
    hint?: string;
    onselect: () => void;
    disabled?: boolean;
    /** `danger` for an action that deletes something. */
    tone?: "danger";
    /** Set on every item of a choice: whether this one is the choice in force. */
    checked?: boolean;
  }
</script>

<script lang="ts">
  import { type Snippet, tick } from "svelte";

  import Icon from "./Icon.svelte";
  import { moveIndex } from "./listbox";
  import { menuPlacement, visibleArea } from "./menu";

  interface Props {
    items: MenuItem[];
    /** The content of the button. */
    trigger: Snippet;
    /** Names the button for screen readers when its content does not. */
    label?: string;
    /** A title above the items. */
    heading?: string;
    /** A short line under the title, e.g. what the items do beyond their label. */
    note?: string;
    /** The side the menu lines up with. */
    align?: "left" | "right";
    /** A round button for an icon alone, e.g. "⋯" or "+"; `label` then names it. */
    round?: boolean;
    /** Names the menu for screen readers, and is the tooltip of the button. */
    title?: string;
    /** The button shows a choice in force. */
    on?: boolean;
    /** A fixed width in pixels, which cuts the labels too long for it; else the menu is as wide as its items. */
    width?: number;
    /** The first item stands apart, above a line. */
    firstApart?: boolean;
    /** A line under the items. */
    footer?: string;
  }

  let {
    items,
    trigger,
    label,
    heading,
    note,
    align = "left",
    round = false,
    title,
    on = false,
    width,
    firstApart = false,
    footer,
  }: Props = $props();

  const menuId = $props.id();
  const noteId = `${menuId}-note`;
  let open = $state(false);
  let button = $state<HTMLButtonElement>();
  let menu = $state<HTMLDivElement>();
  const entries: HTMLButtonElement[] = [];
  /** Where the open menu sits ([`menuPlacement`]). */
  let placement = $state<{ up: boolean; maxHeight: number | null }>({ up: false, maxHeight: null });

  const enabled = $derived(items.map((item) => !item.disabled));
  /** The menu is a choice, not a list of actions. */
  const choice = $derived(items.some((item) => item.checked !== undefined));
  /** The item the menu opens on: the one in force, else the first one enabled. */
  const start = $derived.by(() => {
    const chosen = items.findIndex((item) => item.checked);
    return chosen === -1 ? enabled.indexOf(true) : chosen;
  });

  async function show(at: number) {
    open = true;
    // The items exist once the menu is drawn; it is placed before the focus scrolls to them.
    await tick();
    if (button && menu) {
      const area = visibleArea(button, window.innerHeight);
      placement = menuPlacement(button.getBoundingClientRect(), menu.scrollHeight, area);
    }
    entries[at]?.focus();
  }

  function close(refocus: boolean) {
    open = false;
    if (refocus) button?.focus();
  }

  function onbuttonkey(event: KeyboardEvent) {
    // Up opens a menu of actions at its end; a choice opens on the item in force, with Down.
    if (event.key === "ArrowDown" || (event.key === "ArrowUp" && !choice)) {
      event.preventDefault();
      void show(event.key === "ArrowDown" ? start : enabled.lastIndexOf(true));
    }
  }

  function onmenukey(event: KeyboardEvent, index: number) {
    if (event.key === "Escape") {
      event.preventDefault();
      close(true);
      return;
    }
    if (event.key === "Tab") {
      open = false;
      return;
    }
    const next = moveIndex(event.key, index, enabled);
    if (next === null) return;
    event.preventDefault();
    entries[next]?.focus();
  }

  function run(item: MenuItem) {
    close(true);
    item.onselect();
  }

  function onfocusout(event: FocusEvent) {
    const next = event.relatedTarget as Node | null;
    if (!next || !(event.currentTarget as HTMLElement).contains(next)) open = false;
  }
</script>

<div class="menu-button" {onfocusout}>
  <button
    bind:this={button}
    type="button"
    class="trigger"
    class:round
    class:on
    title={title ?? (round ? label : undefined)}
    aria-haspopup="menu"
    aria-expanded={open}
    aria-controls={open ? menuId : undefined}
    aria-label={label}
    onclick={() => (open ? close(false) : show(start))}
    onkeydown={onbuttonkey}
  >
    {@render trigger()}
  </button>
  {#if open}
    <div
      bind:this={menu}
      id={menuId}
      class="menu {align}"
      class:up={placement.up}
      class:fixed={width !== undefined}
      style:width={width === undefined ? undefined : `${width}px`}
      style:max-height={placement.maxHeight === null ? undefined : `${placement.maxHeight}px`}
      role="menu"
      aria-label={title}
      aria-describedby={note ? noteId : undefined}
    >
      {#if heading}<p class="heading" aria-hidden="true">{heading}</p>{/if}
      {#if note}<p class="note" id={noteId}>{note}</p>{/if}
      {#each items as item, index (index)}
        {#if firstApart && index === 1}<span class="separator" role="separator"></span>{/if}
        <button
          bind:this={entries[index]}
          type="button"
          role={item.checked === undefined ? "menuitem" : "menuitemradio"}
          aria-checked={item.checked}
          class="item"
          class:danger={item.tone === "danger"}
          tabindex="-1"
          disabled={item.disabled}
          onclick={() => run(item)}
          onkeydown={(event) => onmenukey(event, index)}
        >
          <span class="label">{item.label}</span>
          {#if item.hint}<small>{item.hint}</small>{/if}
          {#if item.checked}<Icon name="check" size={13} />{/if}
        </button>
      {/each}
      {#if footer}<p class="footer">{footer}</p>{/if}
    </div>
  {/if}
</div>

<style>
  .menu-button {
    position: relative;
    display: inline-block;
  }

  .trigger {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 30px;
    padding: 0 10px;
    border: 0;
    border-radius: 15px;
    background: var(--fld-bg);
    box-shadow: inset 0 0 0 1px var(--fld-edge);
    color: var(--ink);
    font-size: 12.5px;
    font-weight: 600;
    white-space: nowrap;
    cursor: pointer;
  }

  .round {
    justify-content: center;
    width: 30px;
    padding: 0;
  }

  .trigger.on,
  .trigger[aria-expanded="true"] {
    box-shadow: inset 0 0 0 1.5px var(--jade);
  }

  .trigger.on {
    color: var(--title);
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .trigger.on {
    background: color-mix(in srgb, var(--jade) 12%, var(--card));
  }

  .menu {
    position: absolute;
    z-index: 60;
    top: calc(100% + 5px);
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 100%;
    width: max-content;
    max-width: 320px;
    overflow-y: auto;
    padding: 5px;
    border-radius: 10px;
    background: var(--menu-bg);
    box-shadow: var(--shadow-menu);
  }

  .up {
    top: auto;
    bottom: calc(100% + 5px);
  }

  .left {
    left: 0;
  }

  .right {
    right: 0;
  }

  .heading {
    margin: 4px 10px;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.12em;
    text-transform: uppercase;
  }

  .note {
    max-width: 260px;
    margin: 0 10px 4px;
    color: var(--muted);
    font-size: 11.5px;
    white-space: normal;
  }

  .footer {
    margin: 4px 10px 6px;
    color: var(--muted);
    font-size: 11.5px;
    line-height: 1.4;
  }

  .separator {
    flex: none;
    height: 1px;
    margin: 4px 6px;
    background: var(--rule);
  }

  .item {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 30px;
    padding: 4px 10px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--ink);
    font-size: 13px;
    text-align: left;
    white-space: nowrap;
    cursor: pointer;
  }

  .item:hover:not(:disabled),
  .item:focus-visible {
    outline: none;
    background: var(--menu-hover);
  }

  .item:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .item[aria-checked="true"] {
    color: var(--title);
    font-weight: 600;
  }

  .fixed .label {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .item small {
    flex: 1;
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 400;
    text-align: right;
  }

  .item > :global(svg) {
    color: var(--jade);
  }

  .danger {
    color: var(--warn);
  }
</style>
