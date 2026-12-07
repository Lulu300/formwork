<!-- The Settings screen (SPEC §14): a rail with the sections Appearance, Home, Conversion,
     Advanced, Command line and AI, and Profiles and fields, and one card per group of
     settings. Each change is saved and applies at once. The cards sit side by side from the
     very large layout (1800) up, except the tables and the help cards. A link from another
     screen opens it at a section and scrolls to its anchor (`help.svelte.ts`). Only the
     section shown is mounted: one left takes no memory, and what it looked up on this
     computer stays in `lookups.svelte.ts`, so it comes back at once. -->
<script lang="ts">
  import { tick, untrack } from "svelte";

  import { t } from "$lib/i18n/current.svelte";
  import { appSettings, loadSettings } from "$lib/settings.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import AdvancedSection from "./settings/AdvancedSection.svelte";
  import AppearanceSection from "./settings/AppearanceSection.svelte";
  import CommandLineSection from "./settings/CommandLineSection.svelte";
  import ConversionSection from "./settings/ConversionSection.svelte";
  import FieldsSection from "./settings/FieldsSection.svelte";
  import { anchorId, helpRequest } from "./settings/help.svelte";
  import HomeSection from "./settings/HomeSection.svelte";
  import { showFailure } from "./settings/save.svelte";
  import SectionRail from "./settings/SectionRail.svelte";
  import type { Section } from "./settings/sections";

  interface Props {
    /** The screen is the one shown: the settings are read again on each opening. */
    active: boolean;
  }

  let { active }: Props = $props();

  let section = $state<Section>("appearance");

  $effect(() => {
    if (active) untrack(() => loadSettings().catch(showFailure));
  });

  // A link asked for a place of the help: show its section, then its anchor, with the focus
  // there so that a keyboard or screen reader goes on from it.
  $effect(() => {
    const place = helpRequest.place;
    if (!place) return;
    helpRequest.place = null;
    section = place.section;
    const anchor = place.anchor;
    if (!anchor) return;
    void tick().then(() => {
      const target = document.getElementById(anchorId(place.section, anchor));
      target?.scrollIntoView({ block: "start" });
      target?.focus({ preventScroll: true });
    });
  });
</script>

<div class="screen settings">
  <header class="title">
    <h1>{t("settings.title")}</h1>
    <p>{t("settings.subtitle")}</p>
  </header>

  {#if appSettings.unreadable}
    <Banner tone="warn">{t("settings.unreadable", { path: appSettings.file })}</Banner>
  {/if}

  <div class="layout">
    <SectionRail bind:section panel="settings-panel" />
    <div class="panel" id="settings-panel" role="tabpanel" aria-labelledby="settings-tab-{section}">
      <div class="grid">
        {#if section === "appearance"}
          <AppearanceSection />
        {:else if section === "home"}
          <HomeSection />
        {:else if section === "conversion"}
          <ConversionSection />
        {:else if section === "advanced"}
          <AdvancedSection {active} />
        {:else if section === "cli"}
          <CommandLineSection {active} />
        {:else}
          <FieldsSection />
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .title {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 4px 16px;
    padding: 10px 16px 10px 12px;
    border-radius: var(--radius-card);
    background: var(--card);
    box-shadow: var(--shadow-card);
  }

  h1 {
    margin: 0;
    color: var(--title);
    font-size: 17px;
    font-weight: 600;
  }

  .title p {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  .layout {
    display: grid;
    grid-template-columns: var(--nav-rail) minmax(0, 1fr);
    align-items: start;
    gap: var(--gap);
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    align-content: start;
    gap: var(--gap);
    max-width: var(--settings-max);
  }

  /* A card that takes the whole width, e.g. one with a row of pictures. */
  .grid > :global(.full) {
    grid-column: 1 / -1;
  }

  /* A help card (Command line and AI, Profiles and fields): one per row at every width, so
     none is stretched beside a taller one, and not `.full`, so the pairing below never
     reaches it. */
  .grid > :global(.help) {
    grid-column: 1 / -1;
  }

  @media (max-width: 1099.98px) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }

  /* From the very large layout up, every card is half width but the tables. */
  @media (min-width: 1800px) {
    .grid > :global(.full:not(.table)) {
      grid-column: auto;
    }
  }
</style>
