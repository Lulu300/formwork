<!-- The update banner above the screens (SPEC §14): the new version, "What's new" and
     "Install and restart", or on Linux "Download", which opens the release page. After
     "Install and restart", a progress bar follows the download, then the install, until the
     app restarts. A refused or failed install says so in the banner. "Later" hides it until
     the next check. -->
<script lang="ts">
  import * as api from "$lib/api";
  import { t, uiLanguage } from "$lib/i18n/current.svelte";
  import { percentFormat } from "$lib/intl";
  import LinkButton from "$lib/screens/settings/LinkButton.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { dismissUpdate, downloadedShare, installUpdate, updates } from "$lib/updates.svelte";

  const offer = $derived(updates.offer);
  const failure = $derived(updates.failure);
  const share = $derived(downloadedShare(updates.step));
  const stepLabel = $derived.by(() => {
    if (updates.step?.step === "install") return t("updates.installing");
    if (share === null) return t("updates.downloading");
    return `${t("updates.downloading")} ${percentFormat(uiLanguage()).format(share)}`;
  });

  function openPage() {
    if (offer) void api.openReleasePage(offer.version).catch(() => undefined);
  }
</script>

{#if offer}
  <div class="update">
    <Banner tone={failure ? "warn" : "info"} centred>
      <!-- Its own white space: the banner keeps the line breaks of a text, not of this markup. -->
      <div class="content">
        {t("updates.available", { version: offer.version })}
        <LinkButton onclick={openPage}>{t("updates.whatsNew")}</LinkButton>
        {#if !offer.installs}<span class="more">{t("updates.linux")}</span>{/if}
        {#if updates.installing}
          <span class="progress">
            <span
              class="track"
              class:unknown={share === null}
              role="progressbar"
              aria-label={stepLabel}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={share === null ? undefined : Math.round(share * 100)}
            >
              <span class="fill" style:width={share === null ? null : `${share * 100}%`}></span>
            </span>
            <span class="step">{stepLabel}</span>
          </span>
        {/if}
        {#if failure}
          <span class="more">
            {failure.kind === "permission"
              ? t("updates.permission")
              : t("updates.failed", { message: failure.message })}
          </span>
        {/if}
      </div>
      {#snippet action()}
        <span class="actions">
          <Button size="small" onclick={dismissUpdate} disabled={updates.installing}>
            {t("updates.later")}
          </Button>
          {#if offer.installs}
            <Button size="small" variant="primary" disabled={updates.installing} onclick={installUpdate}>
              {t("updates.install")}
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

  .content {
    white-space: normal;
  }

  .more {
    display: block;
    margin-top: 4px;
  }

  .progress {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 8px;
  }

  .track {
    position: relative;
    flex: 1;
    max-width: 360px;
    height: 6px;
    overflow: hidden;
    border-radius: 3px;
    background: var(--jade-soft);
  }

  .fill {
    position: absolute;
    inset: 0 auto 0 0;
    border-radius: inherit;
    background: var(--jade);
    transition: width 0.2s ease-out;
  }

  /* The size is not known yet, or the installer runs: a segment going across. */
  .unknown .fill {
    width: 30%;
    animation: across 1.4s ease-in-out infinite;
  }

  @keyframes across {
    from {
      left: -30%;
    }

    to {
      left: 100%;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .unknown .fill {
      left: 0;
      width: 100%;
      opacity: 0.5;
      animation: none;
    }
  }

  .step {
    flex: none;
    color: var(--muted);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
  }

  .actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
  }
</style>
