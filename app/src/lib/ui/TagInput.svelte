<!-- A list of values as tags in one field: Enter adds the value typed, ✕ or Delete removes
     a tag, dragging a tag or Alt + arrow moves it. Dragging uses pointer events: Tauri's
     file drop turns off HTML5 drag and drop on Windows. -->
<script lang="ts">
  import { tick } from "svelte";

  import { t } from "$lib/i18n/current.svelte";
  import IconButton from "./IconButton.svelte";
  import { addTag, focusAfterRemoval, moveTag, removeTag } from "./tags";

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
  let input = $state<HTMLInputElement>();

  function set(next: string[]) {
    if (next === values) return;
    values = next;
    onchange?.(next);
  }

  function add() {
    set(addTag(values, draft));
    draft = "";
  }

  function oninputkey(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      add();
    } else if (event.key === "Backspace" && draft === "" && values.length > 0) {
      set(removeTag(values, values.length - 1));
    }
  }

  async function ontagkey(event: KeyboardEvent, index: number) {
    if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      set(removeTag(values, index));
      await focusTag(focusAfterRemoval(index, values.length));
    } else if (event.altKey && (event.key === "ArrowLeft" || event.key === "ArrowRight")) {
      event.preventDefault();
      const to = index + (event.key === "ArrowLeft" ? -1 : 1);
      set(moveTag(values, index, to));
      await focusTag(Math.max(0, Math.min(to, values.length - 1)));
    }
  }

  /** Focuses a tag once the list is drawn again; `null` focuses the text input. */
  async function focusTag(index: number | null) {
    await tick();
    const tag = index === null ? undefined : tags[index]?.querySelector<HTMLElement>(".value");
    (tag ?? input)?.focus();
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
    set(moveTag(values, dragged, over));
    dragged = over;
  }
</script>

<div class="tag-input">
  <ul class="tags">
    <!-- By position: a value may repeat (a hand-written profile), each is a tag. -->
    {#each values as value, index (index)}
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
          onclick={() => set(removeTag(values, index))}
        />
      </li>
    {/each}
  </ul>
  <input
    bind:this={input}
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
