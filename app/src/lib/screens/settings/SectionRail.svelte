<!-- The rail of the Settings screen: one tab per section, an icon and a name (a shorter one
     below the large layout for a long name), with a short summary from the large layout
     (1440) up. The arrow keys, Home and End move between the sections and show them. -->
<script lang="ts">
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { SECTIONS, type Section, sectionForKey } from "./sections";

  interface Props {
    /** The section shown. */
    section: Section;
    /** The id of the panel the tabs control. */
    panel: string;
  }

  let { section = $bindable(), panel }: Props = $props();

  const NAMES: Record<Section, { name: MessageKey; short?: MessageKey; summary: MessageKey }> = {
    appearance: { name: "settings.appearance", summary: "settings.appearanceSummary" },
    home: { name: "settings.home", summary: "settings.homeSummary" },
    conversion: { name: "settings.conversion", summary: "settings.conversionSummary" },
    advanced: { name: "settings.advanced", summary: "settings.advancedSummary" },
    cli: { name: "settings.cli", short: "settings.cliShort", summary: "settings.cliSummary" },
    fields: { name: "settings.fields", short: "settings.fieldsShort", summary: "settings.fieldsSummary" },
  };

  /** The icons of the design, on a 20 × 20 grid. */
  const ICONS: Record<Section, string> = {
    appearance: "M10 3a7 7 0 1 1 0 14 7 7 0 0 1 0-14zM10 3v14",
    home: "M3.5 9L10 3.5 16.5 9v7a1 1 0 0 1-1 1h-3.3v-4.5H7.8V17H4.5a1 1 0 0 1-1-1z",
    conversion: "M3.5 7h11.5l-3-3M16.5 13H5l3 3",
    advanced:
      "M4 5.5h6M14 5.5h2M4 10h2M10 10h6M4 14.5h8M12 3.7a1.8 1.8 0 1 1 0 3.6 1.8 1.8 0 0 1 0-3.6zM8 8.2a1.8 1.8 0 1 1 0 3.6 1.8 1.8 0 0 1 0-3.6zM14 12.7a1.8 1.8 0 1 1 0 3.6 1.8 1.8 0 0 1 0-3.6z",
    cli: "M4 4h12a1 1 0 0 1 1 1v10a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V5a1 1 0 0 1 1-1zM6.5 8l2 2-2 2M10.5 12.5h3",
    fields: "M4 6h12a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1zM6.5 8.2v3.6M9 10h5",
  };

  let tabs = $state<Partial<Record<Section, HTMLButtonElement>>>({});

  function onkeydown(event: KeyboardEvent) {
    const next = sectionForKey(section, event.key);
    if (!next) return;
    event.preventDefault();
    section = next;
    tabs[next]?.focus();
  }
</script>

<nav class="rail" aria-label={t("settings.sections")}>
  <div role="tablist" aria-orientation="vertical" tabindex="-1" {onkeydown}>
    {#each SECTIONS as id (id)}
      <button
        bind:this={tabs[id]}
        type="button"
        role="tab"
        id="settings-tab-{id}"
        class="tab"
        aria-selected={section === id}
        aria-controls={panel}
        tabindex={section === id ? 0 : -1}
        onclick={() => (section = id)}
      >
        <svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true">
          <path d={ICONS[id]} />
          {#if id === "appearance"}<path class="half" d="M10 3a7 7 0 0 1 0 14z" />{/if}
        </svg>
        <span class="text">
          {#if NAMES[id].short}
            <span class="name short">{t(NAMES[id].short)}</span>
            <span class="name long">{t(NAMES[id].name)}</span>
          {:else}
            <span class="name">{t(NAMES[id].name)}</span>
          {/if}
          <span class="summary">{t(NAMES[id].summary)}</span>
        </span>
      </button>
    {/each}
  </div>
</nav>

<style>
  /* The rail stays in view while the cards scroll. */
  .rail {
    position: sticky;
    top: 12px;
    align-self: start;
    padding: 8px 6px;
    border-radius: var(--radius-card);
    background: var(--card);
    box-shadow: var(--shadow-card);
  }

  [role="tablist"] {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .tab {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 5px;
    width: 100%;
    padding: 10px 2px 8px;
    border: 0;
    border-radius: 9px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }

  .tab:hover {
    background: var(--hover);
  }

  .tab[aria-selected="true"] {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--jade);
  }

  svg {
    flex: none;
  }

  path {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  path.half {
    fill: currentColor;
    stroke: none;
    opacity: 0.55;
  }

  .text {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-width: 0;
  }

  .name {
    color: var(--head);
    font-size: 10.5px;
    font-weight: 600;
  }

  .tab[aria-selected="true"] .name {
    color: var(--jade);
  }

  .summary,
  .long {
    display: none;
  }

  @media (max-width: 1099.98px) {
    .rail {
      padding: 8px 4px;
    }

    .name {
      font-size: 9.5px;
    }
  }

  /* From the large layout up, the rail is wide enough for a name and a summary. */
  @media (min-width: 1440px) {
    .rail {
      padding: 10px;
    }

    .tab {
      flex-direction: row;
      gap: 12px;
      padding: 11px 12px;
      text-align: left;
    }

    .text {
      align-items: flex-start;
    }

    .name {
      font-size: 13.5px;
    }

    .long {
      display: inline;
    }

    .short {
      display: none;
    }

    .summary {
      display: block;
      margin-top: 1px;
      color: var(--muted);
      font-size: 11.5px;
    }
  }
</style>
