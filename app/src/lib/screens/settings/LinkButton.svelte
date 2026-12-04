<!-- A button drawn as an underlined link, e.g. "Reset…"; `warn` for an action that
     deletes or resets something. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    onclick: (event: MouseEvent) => void;
    warn?: boolean;
    disabled?: boolean;
    children: Snippet;
  }

  let { onclick, warn = false, disabled = false, children }: Props = $props();
</script>

<button type="button" class="link" class:warn {disabled} {onclick}>{@render children()}</button>

<style>
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--link);
    font-size: 12.5px;
    font-weight: 600;
    line-height: 1.2;
    text-decoration: underline;
    text-decoration-color: var(--line-in);
    text-underline-offset: 3px;
    white-space: nowrap;
    cursor: pointer;
  }

  .warn {
    color: var(--warn);
  }

  .link:disabled {
    opacity: 0.4;
    cursor: default;
  }
</style>
