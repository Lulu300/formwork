<!-- A pill with a short state, e.g. "built-in", "Required" or "Suggested". -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    /** `jade` for a positive or chosen state, `warn` for a problem. */
    tone?: "neutral" | "jade" | "warn";
    children: Snippet;
  }

  let { tone = "neutral", children }: Props = $props();
</script>

<span class="badge {tone}">{@render children()}</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    height: 20px;
    padding: 0 8px;
    border-radius: 10px;
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    line-height: 1;
    text-align: center;
    white-space: nowrap;
    vertical-align: middle;
  }

  .jade {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--title);
  }

  .warn {
    background: var(--warn-soft);
    box-shadow: none;
    color: var(--warn);
  }
</style>
