<!-- A menu of actions opened by a button (WAI-ARIA menu button). The focus moves into the
     menu: the arrows, Home and End move, Enter or Space runs the item, Escape closes and
     brings the focus back to the button. -->
<script lang="ts" module>
  /** An action of a `Menu`. */
  export interface MenuItem {
    label: string;
    /** A short note on the right of the label. */
    hint?: string;
    onselect: () => void;
    disabled?: boolean;
    /** `danger` for an action that deletes something. */
    tone?: "danger";
  }
</script>

<script lang="ts">
  import { type Snippet, tick } from "svelte";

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
  }

  let { items, trigger, label, heading, note, align = "left", round = false }: Props = $props();

  const menuId = $props.id();
  const noteId = `${menuId}-note`;
  let open = $state(false);
  let button = $state<HTMLButtonElement>();
  let menu = $state<HTMLDivElement>();
  let entries = $state<HTMLButtonElement[]>([]);
  /** Where the open menu sits ([`menuPlacement`]). */
  let placement = $state<{ up: boolean; maxHeight: number | null }>({ up: false, maxHeight: null });

  const enabled = $derived(items.map((item) => !item.disabled));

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
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      show(event.key === "ArrowDown" ? enabled.indexOf(true) : enabled.lastIndexOf(true));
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
    title={round ? label : undefined}
    aria-haspopup="menu"
    aria-expanded={open}
    aria-controls={menuId}
    aria-label={label}
    onclick={() => (open ? close(false) : show(enabled.indexOf(true)))}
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
      style:max-height={placement.maxHeight === null ? undefined : `${placement.maxHeight}px`}
      role="menu"
      aria-describedby={note ? noteId : undefined}
    >
      {#if heading}<p class="heading" aria-hidden="true">{heading}</p>{/if}
      {#if note}<p class="note" id={noteId}>{note}</p>{/if}
      {#each items as item, index (item.label)}
        <button
          bind:this={entries[index]}
          type="button"
          role="menuitem"
          class="item"
          class:danger={item.tone === "danger"}
          tabindex="-1"
          disabled={item.disabled}
          onclick={() => run(item)}
          onkeydown={(event) => onmenukey(event, index)}
        >
          <span>{item.label}</span>
          {#if item.hint}<small>{item.hint}</small>{/if}
        </button>
      {/each}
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

  .trigger[aria-expanded="true"] {
    box-shadow: inset 0 0 0 1.5px var(--jade);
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

  .item small {
    flex: 1;
    color: var(--muted);
    font-size: 11.5px;
    text-align: right;
  }

  .danger {
    color: var(--warn);
  }
</style>
