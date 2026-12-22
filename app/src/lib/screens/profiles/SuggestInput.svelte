<!-- A text field that suggests the values already used (D4): typing filters them, the arrow
     keys move between them, Enter or a click takes one, Escape closes the list. Any other
     text is taken as typed. -->
<script lang="ts">
  import { folded } from "$lib/profiles/list";
  import Icon from "$lib/ui/Icon.svelte";

  interface Props {
    value: string;
    suggestions: string[];
    id: string;
    placeholder?: string;
    onchange?: () => void;
  }

  let { value = $bindable(), suggestions, id, placeholder, onchange }: Props = $props();

  let open = $state(false);
  let active = $state(-1);

  const shown = $derived(
    suggestions.filter((suggestion) => folded(suggestion).includes(folded(value)) && suggestion !== value),
  );

  function take(suggestion: string) {
    value = suggestion;
    open = false;
    active = -1;
    onchange?.();
  }

  function onkeydown(event: KeyboardEvent) {
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      open = true;
      const step = event.key === "ArrowDown" ? 1 : -1;
      active = shown.length ? (active + step + shown.length) % shown.length : -1;
    } else if (event.key === "Enter" && open && active >= 0) {
      event.preventDefault();
      take(shown[active]);
    } else if (event.key === "Escape" && open) {
      event.preventDefault();
      open = false;
    }
  }
</script>

<div class="suggest">
  <input
    {id}
    type="text"
    role="combobox"
    aria-expanded={open && shown.length > 0}
    aria-controls="{id}-list"
    aria-autocomplete="list"
    aria-activedescendant={active >= 0 ? `${id}-${active}` : undefined}
    autocomplete="off"
    {placeholder}
    bind:value
    oninput={() => {
      open = true;
      active = -1;
      onchange?.();
    }}
    onfocus={() => (open = true)}
    onblur={() => (open = false)}
    {onkeydown}
  />
  <span class="chevron" aria-hidden="true"><Icon name="chevron" size={14} /></span>
  {#if open && shown.length > 0}
    <ul id="{id}-list" role="listbox" class="list">
      {#each shown as suggestion, index (suggestion)}
        <li
          id="{id}-{index}"
          role="option"
          aria-selected={index === active}
          onmousedown={(event) => {
            event.preventDefault();
            take(suggestion);
          }}
        >
          {suggestion}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .suggest {
    position: relative;
  }

  input {
    padding-right: 30px;
  }

  .chevron {
    position: absolute;
    top: 50%;
    right: 10px;
    display: flex;
    color: var(--muted);
    transform: translateY(-50%);
    pointer-events: none;
  }

  .list {
    position: absolute;
    top: calc(100% + 4px);
    right: 0;
    left: 0;
    z-index: 20;
    max-height: 210px;
    margin: 0;
    padding: 4px;
    overflow: auto;
    border-radius: var(--radius);
    background: var(--menu-bg);
    box-shadow: 0 0 0 1px var(--menu-edge), var(--shadow-menu);
    list-style: none;
  }

  li {
    padding: 6px 10px;
    border-radius: var(--radius-sm);
    color: var(--head);
    font-size: 13.5px;
    cursor: pointer;
  }

  li:hover,
  li[aria-selected="true"] {
    background: var(--menu-hover);
  }
</style>
