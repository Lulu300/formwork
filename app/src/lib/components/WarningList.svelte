<!-- Warnings as `ID: message`, with the line when the warning has one. -->
<script lang="ts">
  import type { Warning } from "$lib/api/results";
  import { t } from "$lib/i18n/current.svelte";

  interface Props {
    warnings: Warning[];
  }

  let { warnings }: Props = $props();

  function where(warning: Warning): string {
    const location = warning.location;
    return location && "line" in location ? ` (${t("warnings.line", { line: location.line })})` : "";
  }
</script>

{#if warnings.length > 0}
  <div class="warnings">
    <h3>{t("warnings.heading", { count: warnings.length })}</h3>
    <ul>
      {#each warnings as warning, index (index)}
        <li><code>{warning.id}</code>: {warning.message}{where(warning)}</li>
      {/each}
    </ul>
  </div>
{/if}

<style>
  .warnings {
    margin-top: 12px;
    padding: 10px 12px;
    border-radius: 10px;
    background: var(--warn-soft);
  }

  h3 {
    margin: 0 0 6px;
    color: var(--warn);
    font-size: 13px;
  }

  ul {
    max-height: 12rem;
    margin: 0;
    padding-left: 1.1rem;
    overflow: auto;
    font-size: 12.5px;
  }

  li {
    /* A long path in a message wraps instead of widening the result. */
    overflow-wrap: anywhere;
  }

  li + li {
    margin-top: 4px;
  }

  code {
    color: var(--head);
    font-weight: 600;
  }

  /* Short windows: the page or dialog scrolls, not a small box inside it (D15). */
  @media (max-height: 720px) {
    ul {
      max-height: none;
    }
  }
</style>
