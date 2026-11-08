<!-- Warnings as `ID: message`, with the line when the warning has one. -->
<script lang="ts">
  import type { Warning } from "$lib/api";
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
  <h3>{t("warnings.heading", { count: warnings.length })}</h3>
  <ul class="warnings">
    {#each warnings as warning, index (index)}
      <li><code>{warning.id}</code>: {warning.message}{where(warning)}</li>
    {/each}
  </ul>
{/if}

<style>
  h3 {
    margin: 1rem 0 0.5rem;
    font-size: 1rem;
  }

  .warnings {
    margin: 0;
    padding: 0.5rem 0.75rem 0.5rem 1.75rem;
    max-height: 12rem;
    overflow: auto;
    border-radius: var(--radius);
    background: var(--warning-soft);
    font-size: 0.9rem;
  }

  .warnings li + li {
    margin-top: 0.25rem;
  }
</style>
