<!-- A list of values as tags in one field: Enter adds the value typed, ✕ or Delete removes
     a tag, dragging a tag or Alt + arrow moves it. Dragging uses pointer events: Tauri's
     file drop turns off HTML5 drag and drop on Windows. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import IconButton from "./IconButton.svelte";

  interface Props {
    values: string[];
    onchange?: (values: string[]) => void;
    /** The id of the text input, for a `<label for>`. */
    id?: string;
    placeholder?: string;
  }

  let { values = $bindable(), onchange, id, placeholder }: Props = $props();

  const hintId = $props.id();
  let draft = $state("");
  /** The tag being dragged. */
  let dragged = $state<number | null>(null);
  let tags = $state<HTMLElement[]>([]);

  function set(next: string[]) {
    values = next;
    onchange?.(next);
  }

  function add() {
    const value = draft.trim();
    draft = "";
    if (value && !values.includes(value)) set([...values, value]);
  }

  function remove(index: number) {
    set(values.filter((_, at) => at !== index));
  }

  function move(from: number, to: number) {
    if (from === to || to < 0 || to >= values.length) return;
    const next = [...values];
    const [value] = next.splice(from, 1);
    next.splice(to, 0, value);
    set(next);
  }

  function oninputkey(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      add();
    } else if (event.key === "Backspace" && draft === "" && values.length > 0) {
      remove(values.length - 1);
    }
  }

  function ontagkey(event: KeyboardEvent, index: number) {
    if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      remove(index);
      focusTag(Math.min(index, values.length - 1));
    } else if (event.altKey && (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
      event.preventDefault();
      const to = index + (event.key === "ArrowLeft" ? -1 : 1);
      move(index, to);
      requestAnimationFrame(() => focusTag(Math.max(0, Math.min(to, values.length - 1))));
    }
  }

  function focusTag(index: number) {
    tags[index]?.querySelector<HTMLElement>(".value")?.focus();
  }

  function onpointerdown(event: PointerEvent, index: number) {
    if (event.button !== 0) return;
    (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
    dragged = index;
  }

  function onpointermove(event: PointerEvent) {
    if (dragged === null) return;
    const over = tags.findIndex((tag) => {
      const box = tag?.getBoundingClientRect();
      return (
        box &&
        event.clientX >= box.left &&
        event.clientX <= box.right &&
        event.clientY >= box.top &&
        event.clientY <= box.bottom
      );
    });
    if (over === -1 || over === dragged) return;
    move(dragged, over);
    dragged = over;
  }
</script>

<div class="tag-input">
  <ul class="tags">
    {#each values as value, index (value)}
      <li bind:this={tags[index]} class="tag" class:dragged={dragged === index}>
        <span
          class="value"
          role="button"
          tabindex="0"
          aria-describedby={hintId}
          onkeydown={(event) => ontagkey(event, index)}
          onpointerdown={(event) => onpointerdown(event, index)}
          {onpointermove}
          onpointerup={() => (dragged = null)}
          onpointercancel={() => (dragged = null)}
        >
          {value}
        </span>
        <IconButton
          icon="close"
          size="small"
          tabindex={-1}
          label={t("tags.remove", { value })}
          onclick={() => remove(index)}
        />
      </li>
    {/each}
  </ul>
  <input
    {id}
    type="text"
    bind:value={draft}
    {placeholder}
    aria-describedby={hintId}
    onkeydown={oninputkey}
    onblur={add}
  />
</div>
<p class="hint" id={hintId}>{t("tags.help")}</p>

<style>
  .tag-input {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    min-height: 36px;
    padding: 5px 8px;
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius);
    background: var(--fld-bg);
  }

  .tag-input:focus-within {
    border-color: var(--jade);
    box-shadow: 0 0 0 3px var(--jade-soft);
  }

  .tags {
    display: contents;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tag {
    display: inline-flex;
    align-items: center;
    gap: 3px;
    height: 24px;
    padding: 0 3px 0 9px;
    border-radius: 6px;
    background: var(--jade-soft);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--head);
    font-size: 12.5px;
    white-space: nowrap;
  }

  .value {
    cursor: grab;
    touch-action: none;
    user-select: none;
  }

  .dragged {
    box-shadow: inset 0 0 0 1.5px var(--jade);
  }

  .dragged .value {
    cursor: grabbing;
  }

  input {
    flex: 1;
    min-width: 8rem;
    min-height: 24px;
    padding: 0 4px;
    border: 0;
    background: transparent;
    box-shadow: none;
  }

  input:focus-visible {
    border: 0;
    box-shadow: none;
  }

  .hint {
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 12px;
  }
</style>
