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
  import { anchorId, helpRequest } from "./settings/help.svelte";
  import { showFailure } from "./settings/save.svelte";
  import SectionRail from "./settings/SectionRail.svelte";
  import type { Section } from "./settings/sections";

  interface Props {
    /** The screen is the one shown: the settings are read again on each opening. */
    active: boolean;
  }

  let { active }: Props = $props();

  const SECTION_LOADERS = {
    appearance: () => import("./settings/AppearanceSection.svelte"),
    home: () => import("./settings/HomeSection.svelte"),
    conversion: () => import("./settings/ConversionSection.svelte"),
    advanced: () => import("./settings/AdvancedSection.svelte"),
    cli: () => import("./settings/CommandLineSection.svelte"),
    fields: () => import("./settings/FieldsSection.svelte"),
  } as const;

  const loaded = new Map<Section, ReturnType<(typeof SECTION_LOADERS)[Section]>>();

  /** Loads a Settings section once and reuses its promise so anchor navigation can await mount. */
  function loadSection<S extends Section>(name: S): ReturnType<(typeof SECTION_LOADERS)[S]> {
    let pending = loaded.get(name);
    if (!pending) {
      pending = SECTION_LOADERS[name]();
      loaded.set(name, pending);
    }
    return pending as ReturnType<(typeof SECTION_LOADERS)[S]>;
  }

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
    void loadSection(place.section).then(async () => {
      await tick();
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
        <div class="grid" hidden={section !== "appearance"}>
          {#await loadSection("appearance") then { default: AppearanceSection }}
            <AppearanceSection />
          {/await}
        </div>
      {/if}
      {#if opened.includes("home")}
        <div class="grid" hidden={section !== "home"}>
          {#await loadSection("home") then { default: HomeSection }}
            <HomeSection />
          {/await}
        </div>
      {/if}
      {#if opened.includes("conversion")}
        <div class="grid" hidden={section !== "conversion"}>
          {#await loadSection("conversion") then { default: ConversionSection }}
            <ConversionSection />
          {/await}
        </div>
      {/if}
      {#if opened.includes("advanced")}
        <div class="grid" hidden={section !== "advanced"}>
          {#await loadSection("advanced") then { default: AdvancedSection }}
            <AdvancedSection active={active && section === "advanced"} />
          {/await}
        </div>
      {/if}
      {#if opened.includes("cli")}
        <div class="grid" hidden={section !== "cli"}>
          {#await loadSection("cli") then { default: CommandLineSection }}
            <CommandLineSection active={active && section === "cli"} />
          {/await}
        </div>
      {/if}
      {#if opened.includes("fields")}
        <div class="grid" hidden={section !== "fields"}>
          {#await loadSection("fields") then { default: FieldsSection }}
            <FieldsSection />
          {/await}
        </div>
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
