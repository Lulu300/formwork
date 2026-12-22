<!-- The heading of a section of the profile editor: its title with a hint, and its controls
     on the right, such as the language. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    hint: string;
    /** A line under the heading; a narrow window then puts the hint under the title. */
    ruled?: boolean;
    children?: Snippet;
  }

  let { title, hint, ruled = false, children }: Props = $props();
</script>

<div class="head" class:ruled>
  <h3>{title} <span class="hint">{hint}</span></h3>
  {@render children?.()}
</div>

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
  }

  .ruled {
    padding-bottom: 10px;
    border-bottom: 1px solid var(--rule);
  }

  h3 {
    margin: 0;
    font-size: 14.5px;
    font-weight: 500;
  }

  .hint {
    margin-left: 8px;
    color: var(--muted);
    font-size: 12px;
    font-weight: 400;
  }

  @media (max-width: 1099.98px) {
    .ruled .hint {
      display: block;
      margin: 2px 0 0;
    }
  }
</style>
