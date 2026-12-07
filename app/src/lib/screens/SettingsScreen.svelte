<!-- The Settings screen (SPEC §14): a rail with the sections Appearance, Home, Conversion,
     Advanced, Command line and AI, and Profiles and fields, and one card per group of
     settings. Each change is saved and applies at once. The cards sit side by side from the
     very large layout (1800) up, except the tables and the help cards. A link from another
     screen opens it at a section and scrolls to its anchor (`help.svelte.ts`). -->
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
  /** The sections shown so far: one not opened yet takes no memory. */
  let opened = $state<Section[]>(["appearance"]);

  /** Shows `next`, mounting it the first time. */
  function show(next: Section) {
    section = next;
    if (!opened.includes(next)) opened.push(next);
  }

  $effect(() => {
    const current = section;
    untrack(() => show(current));
  });

  $effect(() => {
    if (active) untrack(() => loadSettings().catch(showFailure));
  });

  // A link asked for a place of the help: show its section, then its anchor, with the focus
  // there so that a keyboard or screen reader goes on from it.
  $effect(() => {
    const place = helpRequest.place;
    if (!place) return;
    helpRequest.place = null;
    show(place.section);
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
      {#if opened.includes("appearance")}
        <div class="grid" hidden={section !== "appearance"}><AppearanceSection /></div>
      {/if}
      {#if opened.includes("home")}
        <div class="grid" hidden={section !== "home"}><HomeSection /></div>
      {/if}
      {#if opened.includes("conversion")}
        <div class="grid" hidden={section !== "conversion"}><ConversionSection /></div>
      {/if}
      {#if opened.includes("advanced")}
        <div class="grid" hidden={section !== "advanced"}>
          <AdvancedSection active={active && section === "advanced"} />
        </div>
      {/if}
      {#if opened.includes("cli")}
        <div class="grid" hidden={section !== "cli"}>
          <CommandLineSection active={active && section === "cli"} />
        </div>
      {/if}
      {#if opened.includes("fields")}
        <div class="grid" hidden={section !== "fields"}><FieldsSection /></div>
      {/if}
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

  .grid[hidden] {
    display: none;
  }

  /* A card that takes the whole width, e.g. one with a row of pictures. */
  .grid > :global(.full) {
    grid-column: 1 / -1;
  }

  /* A help card (Command line and AI, Profiles and fields): one per row at every width, so
     none is stretched beside a taller one, and not `.full`, so the pairing below never
     reaches it. From the very large layout up, its lines would grow too long: it is capped. */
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

    .grid > :global(.help) {
      max-width: 1200px;
    }
  }
</style>
