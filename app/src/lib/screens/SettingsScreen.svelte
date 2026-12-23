<!-- The Settings screen (SPEC §14): a rail with the sections Appearance, Home, Conversion,
     Advanced, Command line and AI, and Profiles and fields, and one card per group of
     settings. Each change is saved and applies at once. Only the active section stays
     mounted so switching sections frees DOM nodes and preview images immediately while
     reopening stays instant from the cached module. A link from another screen opens it at
     a section and scrolls to its anchor (`help.svelte.ts`). -->
<script lang="ts" module>
  import type { Section } from "./settings/sections";

  const SECTION_LOADERS = {
    appearance: () => import("./settings/AppearanceSection.svelte"),
    home: () => import("./settings/HomeSection.svelte"),
    conversion: () => import("./settings/ConversionSection.svelte"),
    advanced: () => import("./settings/AdvancedSection.svelte"),
    cli: () => import("./settings/CommandLineSection.svelte"),
    fields: () => import("./settings/FieldsSection.svelte"),
  } as const;

  type SectionModules = {
    [K in Section]: Awaited<ReturnType<(typeof SECTION_LOADERS)[K]>>["default"];
  };

  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- never shown
  const pending = new Map<Section, Promise<void>>();
  let cached = $state.raw<Partial<SectionModules>>({});

  /** Loads a Settings section module once and caches it for synchronous remounts. */
  function loadSection(name: Section): Promise<void> {
    if (cached[name]) return Promise.resolve();
    let inflight = pending.get(name);
    if (!inflight) {
      inflight = SECTION_LOADERS[name]().then((mod) => {
        cached = { ...cached, [name]: mod.default };
      });
      pending.set(name, inflight);
    }
    return inflight;
  }
</script>

<script lang="ts">
  import { tick, untrack } from "svelte";

  import { t } from "#lib/i18n/current.svelte.ts";
  import { appSettings, loadSettings } from "#lib/settings.svelte.ts";
  import Banner from "#lib/ui/Banner.svelte";
  import { anchorId, helpRequest, settingsView } from "./settings/help.svelte";
  import { showFailure } from "./settings/save.svelte";
  import SectionRail from "./settings/SectionRail.svelte";

  interface Props {
    /** The screen is the one shown: the settings are read again on each opening. */
    active: boolean;
  }

  let { active }: Props = $props();

  $effect(() => {
    void loadSection(settingsView.section);
  });

  $effect(() => {
    if (active) untrack(() => void loadSettings().catch(showFailure));
  });

  // A link asked for a place of the help: show its section, wait for its module and mount,
  // then scroll and focus its anchor.
  $effect(() => {
    const place = helpRequest.place;
    if (!place) return;
    helpRequest.place = null;
    settingsView.section = place.section;
    const anchor = place.anchor;
    if (!anchor) return;
    void loadSection(place.section).then(async () => {
      if (settingsView.section !== place.section) return;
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
    <SectionRail bind:section={settingsView.section} panel="settings-panel" />
    <div class="panel" id="settings-panel" role="tabpanel" aria-labelledby="settings-tab-{settingsView.section}">
      {#if settingsView.section === "appearance" && cached.appearance}
        <div class="grid"><cached.appearance /></div>
      {:else if settingsView.section === "home" && cached.home}
        <div class="grid"><cached.home /></div>
      {:else if settingsView.section === "conversion" && cached.conversion}
        <div class="grid"><cached.conversion /></div>
      {:else if settingsView.section === "advanced" && cached.advanced}
        <div class="grid"><cached.advanced {active} /></div>
      {:else if settingsView.section === "cli" && cached.cli}
        <div class="grid"><cached.cli {active} /></div>
      {:else if settingsView.section === "fields" && cached.fields}
        <div class="grid"><cached.fields /></div>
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
