<!-- A decimal number field, typed and shown with the decimal sign of the UI language
     (`1,25`), with its unit after it. The arrow keys move it by `step`. A number is given
     to `onchange` once typed (Enter, an arrow key or leaving the field) and between `min`
     and `max`;
     another text is marked invalid until fixed, and leaving the field puts the value
     back. With `optional`, an empty field gives `null`. -->
<script lang="ts">
  import { uiLanguage } from "#lib/i18n/current.svelte.ts";
  import { formatNumber, parseNumber, rounded, stepped } from "./number";

  interface Props {
    value: number | null;
    min: number;
    max: number;
    step: number;
    /** Shown after the number, e.g. `cm`. */
    unit?: string;
    label: string;
    /** An empty field is allowed and gives `null`. */
    optional?: boolean;
    placeholder?: string;
    onchange: (value: number | null) => void;
  }

  let { value, min, max, step, unit = "", label, optional = false, placeholder = "", onchange }: Props = $props();

  const shown = (number: number | null) => (number === null ? "" : formatNumber(number, uiLanguage()));
  // svelte-ignore state_referenced_locally
  let text = $state(shown(value));
  let editing = $state(false);

  // The value changed from outside: the field shows it, unless the user is typing.
  $effect(() => {
    const next = shown(value);
    if (!editing) text = next;
  });

  /** What the text gives: a number in range, `null` for an empty optional field, `undefined` when invalid. */
  function read(input: string): number | null | undefined {
    if (input.trim() === "") return optional ? null : undefined;
    const number = parseNumber(input);
    return number !== null && number >= min && number <= max ? rounded(number) : undefined;
  }

  const invalid = $derived(read(text) === undefined);

  function commit() {
    const next = read(text);
    if (next === undefined) {
      text = shown(value);
      return;
    }
    text = shown(next);
    if (next !== value) onchange(next);
  }

  function keydown(event: KeyboardEvent) {
    if (event.key === "Enter") {
      commit();
    } else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      event.preventDefault();
      const start = read(text) ?? value ?? min;
      text = shown(stepped(start, event.key === "ArrowUp" ? 1 : -1, step, min, max));
      commit();
    }
  }
</script>

<label class="number" class:empty={text === ""}>
  <input
    type="text"
    inputmode="decimal"
    aria-label={label}
    aria-invalid={invalid}
    {placeholder}
    bind:value={text}
    onfocus={() => (editing = true)}
    onblur={() => {
      editing = false;
      commit();
    }}
    onkeydown={keydown}
  />
  {#if unit}<span class="unit" aria-hidden="true">{unit}</span>{/if}
</label>

<style>
  .number {
    position: relative;
    display: flex;
    align-items: center;
    width: 100%;
  }

  .number input {
    min-height: 34px;
    padding-right: 34px;
    text-align: right;
  }

  .number.empty input {
    padding-right: 12px;
    text-align: left;
  }

  .unit {
    position: absolute;
    right: 12px;
    color: var(--muted);
    font-size: 13px;
    pointer-events: none;
  }

  .empty .unit {
    display: none;
  }
</style>
