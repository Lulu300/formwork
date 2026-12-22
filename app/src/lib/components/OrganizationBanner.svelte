<!-- The line at the top of a profile list filtered by the organization of the top bar
     (D23), with the way back to every organization. Nothing without a filter. -->
<script lang="ts">
  import { elided, t } from "$lib/i18n/current.svelte";
  import { NO_ORGANIZATION } from "$lib/organization";
  import { chooseOrganization, chosenOrganization } from "$lib/organization.svelte";
  import FilterBanner from "./FilterBanner.svelte";

  const chosen = $derived(chosenOrganization());
  const [before, after] = $derived(t("organization.banner").split("{name}"));
</script>

{#if chosen !== null}
  <FilterBanner icon="building" back={t("organization.showAll")} onback={() => chooseOrganization(null)}>
    {#if chosen === NO_ORGANIZATION}
      {t("organization.bannerNone")}
    {:else}
      {elided(before, chosen)}<b>{chosen}</b>{after}
    {/if}
  </FilterBanner>
{/if}
