<!-- The line at the top of a profile list filtered by the organization of the top bar
     (D23), with the way back to every organization. Nothing without a filter. -->
<script lang="ts">
  import { elided, t } from "$lib/i18n/current.svelte";
  import { NO_ORGANIZATION } from "$lib/organization";
  import { chooseOrganization, chosenOrganization } from "$lib/organization.svelte";
  import Icon from "$lib/ui/Icon.svelte";

  const chosen = $derived(chosenOrganization());
  const [before, after] = $derived(t("organization.banner").split("{name}"));
</script>

{#if chosen !== null}
  <div class="banner" role="status">
    <Icon name="building" size={15} />
    <span>
      {#if chosen === NO_ORGANIZATION}
        {t("organization.bannerNone")}
      {:else}
        {elided(before, chosen)}<b>{chosen}</b>{after}
      {/if}
    </span>
    <button type="button" class="link" onclick={() => chooseOrganization(null)}>
      {t("organization.showAll")}
    </button>
  </div>
{/if}

<style>
  .banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 9px 12px;
    border-radius: 9px;
    background: var(--stage);
    box-shadow: inset 0 0 0 1px var(--rule);
    color: var(--ink);
    font-size: 12.5px;
  }

  .banner > :global(svg) {
    color: var(--jade);
  }

  b {
    color: var(--title);
  }

  .link {
    margin-left: auto;
    padding: 0;
    border: 0;
    background: none;
    color: var(--link);
    font-size: 12.5px;
    font-weight: 600;
    text-decoration: underline;
    text-decoration-color: var(--line-in);
    text-underline-offset: 3px;
    cursor: pointer;
  }
</style>
