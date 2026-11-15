<!-- A button. Primary: filled pine green in light, a jade outline in the dark themes.
     Destructive: the warning colour, filled in light and outlined in the dark themes.
     Outline: everything else. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { HTMLButtonAttributes } from "svelte/elements";

  interface Props extends HTMLButtonAttributes {
    variant?: "primary" | "outline" | "destructive";
    /** `large` is the full-width main action of a screen, e.g. Convert. */
    size?: "small" | "normal" | "large";
    children: Snippet;
  }

  let { variant = "outline", size = "normal", type = "button", children, ...rest }: Props = $props();
</script>

<button {type} class="button {variant} {size}" {...rest}>{@render children()}</button>

<style>
  .button {
    display: inline-flex;
    flex: none;
    align-items: center;
    justify-content: center;
    gap: 7px;
    height: 32px;
    padding: 0 12px;
    border: 1px solid var(--line-in);
    border-radius: 7px;
    background: transparent;
    color: var(--ink);
    font-size: 13px;
    font-weight: 600;
    line-height: 1;
    white-space: nowrap;
    cursor: pointer;
  }

  .button:hover:not(:disabled) {
    border-color: var(--line-hover);
    background: var(--hover);
  }

  .button:disabled {
    opacity: 0.4;
    cursor: default;
  }

  .small {
    height: 28px;
    padding: 0 10px;
    font-size: 12px;
  }

  .large {
    width: 100%;
    height: 50px;
    gap: 12px;
    border-radius: 9px;
    font-size: 17px;
  }

  .primary {
    border-color: var(--go);
    background: var(--go);
    color: var(--on-go);
  }

  .primary:hover:not(:disabled) {
    border-color: var(--pin);
    background: var(--pin);
    filter: brightness(1.12);
  }

  .destructive {
    border-color: var(--warn);
    background: var(--warn);
    color: #ffffff;
  }

  .destructive:hover:not(:disabled) {
    border-color: var(--warn);
    background: var(--warn);
    filter: brightness(1.1);
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .primary {
    border: 1.5px solid var(--go);
    background: transparent;
    color: var(--gotxt);
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .primary:hover:not(:disabled) {
    background: var(--jade-tint);
    filter: none;
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .destructive {
    border: 1.5px solid var(--warn);
    background: transparent;
    color: var(--warn);
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .destructive:hover:not(:disabled) {
    background: var(--warn-soft);
    filter: none;
  }
</style>
