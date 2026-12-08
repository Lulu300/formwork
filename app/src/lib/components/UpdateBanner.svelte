<!-- The update banner above the screens (SPEC §14): the new version, "What's new" and
     "Install and restart", or on Linux "Download", which opens the release page. A refused
     or failed install says so in the banner. "Later" hides it until the next check. -->
<script lang="ts">
  import * as api from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import LinkButton from "$lib/screens/settings/LinkButton.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { dismissUpdate, installUpdate, updates } from "$lib/updates.svelte";

  const offer = $derived(updates.offer);
  const failure = $derived(updates.failure);

  function openPage() {
    if (offer) void api.openReleasePage(offer.version).catch(() => undefined);
  }
</script>

{#if offer}
  <div class="update">
    <Banner tone={failure ? "warn" : "info"}>
      {t("updates.available", { version: offer.version })}
      <LinkButton onclick={openPage}>{t("updates.whatsNew")}</LinkButton>
      {#if !offer.installs}<span class="more">{t("updates.linux")}</span>{/if}
      {#if failure}
        <span class="more">
          {failure.kind === "permission"
            ? t("updates.permission")
            : t("updates.failed", { message: failure.message })}
        </span>
      {/if}
      {#snippet action()}
        <span class="actions">
          <Button size="small" onclick={dismissUpdate} disabled={updates.installing}>
            {t("updates.later")}
          </Button>
          {#if offer.installs}
            <Button size="small" variant="primary" disabled={updates.installing} onclick={installUpdate}>
              {updates.installing ? t("updates.installing") : t("updates.install")}
            </Button>
          {:else}
            <Button size="small" variant="primary" onclick={openPage}>{t("updates.download")}</Button>
          {/if}
        </span>
      {/snippet}
    </Banner>
  </div>
{/if}

<style>
  .update {
    flex: none;
    padding: 12px var(--page-px) 0;
  }

  .more {
    display: block;
    margin-top: 4px;
  }

  .actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
  }
</style>
