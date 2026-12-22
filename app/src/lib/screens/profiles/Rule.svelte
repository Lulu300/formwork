<!-- A setting of a section of the profile editor: its text, then its control on the right,
     which goes under the text when the row is too narrow for both. A setting inside the
     `extra` of another one is a line of it, without space or rule of its own. -->
<script lang="ts">
  import type { ComponentProps, Snippet } from "svelte";

  import RuleText from "./RuleText.svelte";

  interface Props extends Omit<ComponentProps<typeof RuleText>, "title"> {
    /** Without a title, `children` is the whole row, e.g. a switch, which carries its label. */
    title?: string;
    /** The control. */
    children?: Snippet;
    /** The CSS width of the control, for one that fills it, such as a list; else its own. */
    width?: string;
    /** The setting belongs to the one above: indented. */
    sub?: boolean;
    /** The control takes lines of its own, under the text. */
    stacked?: boolean;
    /** More lines under the text and the control. */
    extra?: Snippet;
  }

  let { title, children, width, sub = false, stacked = false, extra, ...text }: Props = $props();
</script>

<div class="rule" class:sub class:stacked>
  {#if title}<RuleText {title} {...text} />{/if}
  {#if children && title && !stacked}
    <div class="control" class:filled={width} style:width>{@render children()}</div>
  {:else}
    {@render children?.()}
  {/if}
  {@render extra?.()}
</div>

<style>
  .rule {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 11px 0;
    border-bottom: 1px solid var(--rule);
  }

  .rule > :global(.rule) {
    flex-basis: 100%;
    padding-block: 0;
    border-bottom: 0;
  }

  .sub {
    padding-left: 16px;
  }

  .stacked {
    flex-direction: column;
    align-items: stretch;
  }

  .stacked :global(.rule-text) {
    flex: none;
  }

  .control {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    max-width: 100%;
  }

  .control.filled {
    display: block;
  }
</style>
