<!-- Language codes as small pills (FR, EN, DE…). With `onselect` they are a choice: one
     pill is chosen, and the arrow keys move between them. -->
<script lang="ts">
  interface Props {
    /** Language codes, e.g. `fr`; shown in upper case. */
    languages: string[];
    /** The chosen language, when the pills are a choice. */
    selected?: string;
    /** Makes the pills a choice. */
    onselect?: (language: string) => void;
    /** Names the group for screen readers. */
    label: string;
    /** Languages marked with a jade dot, e.g. while their preview is being made. */
    marked?: string[];
  }

  let { languages, selected, onselect, label, marked = [] }: Props = $props();

  let pills = $state<HTMLButtonElement[]>([]);

  function onkeydown(event: KeyboardEvent, index: number) {
    const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
    if (!step || !onselect) return;
    event.preventDefault();
    const next = (index + step + languages.length) % languages.length;
    onselect(languages[next]);
    pills[next]?.focus();
  }
</script>

{#if onselect}
  <div class="pills" role="radiogroup" aria-label={label}>
    {#each languages as language, index (language)}
      <button
        bind:this={pills[index]}
        type="button"
        role="radio"
        class="pill"
        class:marked={marked.includes(language)}
        aria-checked={language === selected}
        tabindex={language === selected || (!selected && index === 0) ? 0 : -1}
        onclick={() => onselect(language)}
        onkeydown={(event) => onkeydown(event, index)}
      >
        {language.toUpperCase()}
      </button>
    {/each}
  </div>
{:else}
  <ul class="pills" aria-label={label}>
    {#each languages as language (language)}
      <li class="pill" class:marked={marked.includes(language)}>{language.toUpperCase()}</li>
    {/each}
  </ul>
{/if}

<style>
  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .pill {
    display: inline-grid;
    place-items: center;
    height: 18px;
    padding: 0 5px;
    border: 0;
    border-radius: 4px;
    background: transparent;
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--muted);
    font-family: var(--font-mono);
    font-size: 9.5px;
    font-weight: 600;
    letter-spacing: 0.03em;
  }

  button.pill {
    height: 24px;
    padding: 0 8px;
    font-size: 11px;
    cursor: pointer;
  }

  .marked {
    position: relative;
  }

  .marked::after {
    content: "";
    position: absolute;
    top: -3px;
    right: -3px;
    width: 7px;
    height: 7px;
    border: 1.5px solid var(--card);
    border-radius: 50%;
    background: var(--jade);
  }

  button.pill[aria-checked="true"] {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1.5px var(--jade);
    color: var(--title);
  }
</style>
