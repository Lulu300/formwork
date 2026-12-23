<!-- One fixed text of a Word template, as a field (4.7, TPL-32): its text in inputs that
     grow with it, and its tokens (a field, the page number, a box…), tabs and line breaks
     as chips between them, which cannot be removed or moved. The arrow keys go from one
     input to the next across a chip. Read-only, it shows the original the same way, muted. -->
<script lang="ts">
  import { tick } from "svelte";

  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import type { Segment } from "./template-texts";

  interface Props {
    parts: Segment[];
    /** The name a token's chip shows. */
    name: (token: string) => string;
    /** For screen readers: what the line is. */
    label: string;
    readonly?: boolean;
    /** The line differs from the template's text: drawn in the accent colour. */
    changed?: boolean;
    invalid?: boolean;
    onchange?: (parts: Segment[]) => void;
  }

  let { parts, name, label, readonly = false, changed = false, invalid = false, onchange }: Props = $props();

  const inputs: HTMLInputElement[] = [];

  function edit(index: number, text: string) {
    onchange?.(parts.map((part, at) => (at === index ? { kind: "text", text } : part)));
  }

  /** Goes to the input `index` of the line, at its start or its end. */
  async function go(index: number, atEnd: boolean) {
    await tick();
    const input = inputs[index];
    if (!input) return;
    input.focus();
    const at = atEnd ? input.value.length : 0;
    input.setSelectionRange(at, at);
  }

  /** The arrow keys cross a chip: from the start of an input to the end of the one before, and back. */
  function keydown(event: KeyboardEvent, index: number) {
    const input = event.currentTarget as HTMLInputElement;
    const start = input.selectionStart === 0 && input.selectionEnd === 0;
    const end = input.selectionStart === input.value.length;
    const step = event.key === "ArrowLeft" && start ? -2 : event.key === "ArrowRight" && end ? 2 : 0;
    if (step !== 0 && parts[index + step]) {
      event.preventDefault();
      void go(index + step, step < 0);
    }
  }

  /** The text of a chip that is no token. */
  const OTHER: Record<"tab" | "break", MessageKey> = { tab: "texts.tokenTab", break: "texts.tokenLineBreak" };
</script>

{#snippet chip(part: Exclude<Segment, { kind: "text" }>)}
  <span class="chip" title={part.kind === "token" ? `{${part.token}}` : undefined}>
    {part.kind === "token" ? name(part.token) : t(OTHER[part.kind])}
  </span>
{/snippet}

{#if readonly}
  <div class="line readonly" aria-label={label}>
    {#each parts as part, index (index)}
      {#if part.kind === "text"}<span class="text">{part.text}</span>{:else}{@render chip(part)}{/if}
    {/each}
  </div>
{:else}
  <!-- A click beside the inputs types at the end; the keyboard reaches each input itself. -->
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <div
    class="line"
    class:changed
    class:invalid
    role="group"
    aria-label={label}
    onclick={(event) => event.target === event.currentTarget && go(parts.length - 1, true)}
  >
    {#each parts as part, index (index)}
      {#if part.kind === "text"}
        <span class="grow" class:last={index === parts.length - 1} data-text={part.text}>
          <input
            bind:this={inputs[index]}
            type="text"
            size="1"
            aria-label={label}
            value={part.text}
            oninput={(event) => edit(index, event.currentTarget.value)}
            onkeydown={(event) => keydown(event, index)}
          />
        </span>
      {:else}
        {@render chip(part)}
      {/if}
    {/each}
  </div>
{/if}

<style>
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 2px 3px;
    min-width: 0;
    min-height: 34px;
    padding: 4px 10px;
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius);
    background: var(--fld-bg);
    color: var(--head);
    font-size: 13.5px;
    cursor: text;
  }

  .line:hover {
    border-color: var(--fld-hot);
  }

  .line:focus-within {
    border-color: var(--jade);
    box-shadow: 0 0 0 3px var(--jade-soft);
  }

  .line.changed {
    border-color: var(--jade);
  }

  .line.invalid {
    border-color: var(--warn);
  }

  .readonly,
  .readonly:hover {
    border-color: transparent;
    background: var(--fill);
    color: var(--muted);
    cursor: default;
  }

  .text {
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  /* An input as wide as its text: the hidden copy after it sizes their shared cell. */
  .grow {
    display: inline-grid;
    min-width: 4px;
    max-width: 100%;
  }

  .grow.last {
    flex: 1 1 auto;
  }

  .grow::after {
    content: attr(data-text) " ";
    visibility: hidden;
    white-space: pre;
    overflow: hidden;
  }

  .grow::after,
  .grow input {
    grid-area: 1 / 1;
    font: inherit;
  }

  .grow input {
    width: 100%;
    min-width: 0;
    min-height: 24px;
    padding: 0;
    border: 0;
    background: transparent;
    box-shadow: none;
    color: inherit;
    font-size: inherit;
  }

  .grow input:focus-visible {
    border: 0;
    box-shadow: none;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    height: 22px;
    padding: 0 7px;
    border-radius: 6px;
    background: var(--jade-soft);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--head);
    font-size: 12px;
    white-space: nowrap;
    user-select: none;
  }

  .readonly .chip {
    background: var(--card);
    box-shadow: inset 0 0 0 1px var(--rule);
    color: var(--muted);
  }
</style>
