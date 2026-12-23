<!-- The app shell (SPEC §14): the top bar with the logo, the tagline, the organization
     filter and the Convert, Profiles and Settings tabs; the update banner and the screens
     below; the overlay slot, the confirmations, the window of a failed PDF, the window after
     an update and the messages above them. Convert stays mounted to preserve active work;
     Profiles stays mounted while an editor is open (keeping unsaved drafts) and unmounts
     its list when hidden; Settings unmounts when hidden (remembering its active section).
     On macOS the top bar is the title bar: the window buttons sit in it and it moves
     the window. -->
<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { type Component, onMount } from "svelte";

  import * as appApi from "#lib/api/app.ts";
  import * as resultsApi from "#lib/api/results.ts";
  import OrganizationMenu from "#lib/components/OrganizationMenu.svelte";
  import PdfFailureHost from "#lib/components/PdfFailureHost.svelte";
  import UpdateBanner from "#lib/components/UpdateBanner.svelte";
  import { onMac, startAppearance } from "#lib/appearance.svelte.ts";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { TABS, type Tab, nav } from "#lib/nav.svelte.ts";
  import { reloadProfiles } from "#lib/profiles.svelte.ts";
  import ConvertScreen from "#lib/screens/ConvertScreen.svelte";
  import ColumnToggle from "#lib/screens/home/ColumnToggle.svelte";
  import ImportHost from "#lib/screens/profiles/ImportHost.svelte";
  import { appSettings, applyLanguage, loadSettings } from "#lib/settings.svelte.ts";
  import AlertHost from "#lib/ui/AlertHost.svelte";
  import Banner from "#lib/ui/Banner.svelte";
  import LoadFailed from "#lib/ui/LoadFailed.svelte";
  import Logo from "#lib/ui/Logo.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import ToastHost from "#lib/ui/ToastHost.svelte";
  import { checkAtStart, noteAtStart, updates } from "#lib/updates.svelte.ts";

  const LABELS: Record<Tab, MessageKey> = {
    convert: "tabs.convert",
    profiles: "tabs.profiles",
    settings: "tabs.settings",
  };

  let error = $state<string | null>(null);
  const tabs: Record<string, HTMLButtonElement> = {};

  type TabScreen = Component<{ active: boolean }>;
  let ProfilesScreen = $state.raw<TabScreen | null>(null);
  let SettingsScreen = $state.raw<TabScreen | null>(null);

  const showProfiles = $derived(nav.tab === "profiles" || nav.view("profiles").name === "profile");
  const showSettings = $derived(nav.tab === "settings");

  $effect(() => {
    if (showProfiles && !ProfilesScreen) {
      void import("#lib/screens/ProfilesScreen.svelte").then((mod) => (ProfilesScreen = mod.default));
    }
  });

  $effect(() => {
    if (showSettings && !SettingsScreen) {
      void import("#lib/screens/SettingsScreen.svelte").then((mod) => (SettingsScreen = mod.default));
    }
  });

  // The settings first: they choose the UI language and the look. The window, hidden until
  // then (tauri.conf.json), shows once its theme and size are applied.
  onMount(() => {
    let stop: (() => void) | undefined;
    void (async () => {
      try {
        await loadSettings().catch(show);
        await applyLanguage().catch(show);
        stop = await startAppearance();
      } finally {
        await getCurrentWindow().show().catch(() => undefined);
      }
      // After an update the window comes to the front and says so; never during a tour.
      void noteAtStart();
      await reloadProfiles().catch(show);
      const steps = await appApi.tour().catch(() => null);
      // A tour shows the screens as they are: no update banner over them.
      if (steps) void import("#lib/tour.ts").then((tour) => tour.run(steps));
      else checkAtStart(appSettings.settings);
    })();
    return () => stop?.();
  });

  function show(failure: unknown) {
    error = resultsApi.commandError(failure).message;
  }

  /** The arrow keys, Home and End move between the tabs and show them. */
  function ontabkey(event: KeyboardEvent, index: number) {
    const moves: Record<string, number> = {
      ArrowRight: index + 1,
      ArrowLeft: index - 1,
      Home: 0,
      End: TABS.length - 1,
    };
    if (!(event.key in moves)) return;
    event.preventDefault();
    const next = TABS[(moves[event.key] + TABS.length) % TABS.length];
    nav.showTab(next);
    tabs[next]?.focus();
  }
</script>

<div class="app" class:mac={onMac}>
  <div class="app-frame">
    <header class="top-bar" data-tauri-drag-region>
      <!-- The folder column button of the home page, on the side of the column. -->
      <ColumnToggle side="left" />
      <h1 class="brand"><Logo /></h1>
      <p class="tagline" data-tauri-drag-region>{t("app.tagline")}</p>
      <div class="organization" data-tauri-drag-region><OrganizationMenu /></div>
      <div class="tabs" role="tablist">
        {#each TABS as id, index (id)}
          <button
            bind:this={tabs[id]}
            type="button"
            role="tab"
            id="tab-{id}"
            class="tab"
            aria-selected={nav.tab === id}
            aria-controls="panel-{id}"
            tabindex={nav.tab === id ? 0 : -1}
            onclick={() => nav.showTab(id)}
            onkeydown={(event) => ontabkey(event, index)}
          >
            {t(LABELS[id])}
          </button>
        {/each}
      </div>
      <ColumnToggle side="right" />
    </header>

    <main class="screens">
      {#if error}
        <div class="startup-error">
          <Banner tone="error">{t("error.prefix", { message: error }) || error}</Banner>
        </div>
      {/if}
      <UpdateBanner />
      <div
        class="panel"
        role="tabpanel"
        id="panel-convert"
        aria-labelledby="tab-convert"
        hidden={nav.tab !== "convert"}
      >
        {#if nav.wasShown("convert")}
          <ConvertScreen active={nav.tab === "convert"} />
        {/if}
      </div>
      <div
        class="panel"
        role="tabpanel"
        id="panel-profiles"
        aria-labelledby="tab-profiles"
        hidden={nav.tab !== "profiles"}
      >
        {#if showProfiles && ProfilesScreen}
          <ProfilesScreen active={nav.tab === "profiles"} />
        {/if}
      </div>
      <div
        class="panel"
        role="tabpanel"
        id="panel-settings"
        aria-labelledby="tab-settings"
        hidden={nav.tab !== "settings"}
      >
        {#if showSettings && SettingsScreen}
          <SettingsScreen active={nav.tab === "settings"} />
        {/if}
      </div>

      <!-- The overlay slot: a full view above the screen of its tab, e.g. the profile picker
           of Settings. -->
      {#if nav.overlay && nav.overlay.tab === nav.tab}
        <div class="overlay">
          <nav.overlay.component {...nav.overlay.props} />
        </div>
      {/if}
    </main>
  </div>
  <ImportHost />
  <PdfFailureHost />
  {#if updates.note}
    {#await import("#lib/components/UpdatedDialog.svelte")}
      <Spinner label={t("editor.loading")} />
    {:then { default: UpdatedDialog }}
      <UpdatedDialog note={updates.note} onclose={() => (updates.note = null)} />
    {:catch}
      <LoadFailed />
    {/await}
  {/if}
  <AlertHost />
  <ToastHost />
</div>

<style>
  .app,
  .app-frame {
    height: 100%;
  }

  /* The top bar height, which the screens below it may need to fit the window. */
  .app {
    --top-bar: 48px;
  }

  /* On macOS the top bar keeps the height of the window buttons of the overlay title bar,
     which do not zoom. */
  .app.mac {
    --top-bar: calc(48px / var(--zoom, 1));
  }

  .app-frame {
    display: flex;
    flex-direction: column;
  }

  .top-bar {
    display: flex;
    flex: none;
    align-items: center;
    gap: 18px;
    height: var(--top-bar);
    padding: 0 26px 0 16px;
    border-bottom: 1px solid var(--rule);
    background: var(--bg);
    user-select: none;
    -webkit-user-select: none;
  }

  /* Room for the window buttons, which keep their size and place whatever the interface
     size. */
  .mac .top-bar {
    padding-left: calc(84px / var(--zoom, 1));
  }

  .brand {
    margin: 0;
    line-height: 0;
  }

  .tagline {
    min-width: 0;
    margin: 0;
    overflow: hidden;
    color: var(--muted);
    font-size: 12.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .organization {
    display: flex;
    flex: 1;
    align-items: center;
    justify-content: flex-end;
    align-self: stretch;
  }

  .tabs {
    display: flex;
    flex: none;
    gap: 22px;
  }

  .tab {
    position: relative;
    height: 36px;
    padding: 0 2px;
    border: 0;
    background: transparent;
    color: var(--muted);
    font-size: 14px;
    font-weight: 500;
    cursor: pointer;
  }

  .tab:hover {
    color: var(--head);
  }

  .tab[aria-selected="true"] {
    color: var(--head);
    font-weight: 600;
  }

  .tab[aria-selected="true"]::after {
    content: "";
    position: absolute;
    right: 0;
    bottom: 2px;
    left: 0;
    height: 2px;
    background: var(--pin);
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .tab[aria-selected="true"]::after {
    background: var(--jade);
  }

  .screens {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;
    min-height: 0;
    background: var(--stage);
  }

  .panel {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }

  .panel[hidden] {
    display: none;
  }

  .startup-error {
    padding: 12px var(--page-px) 0;
  }

  .overlay {
    position: absolute;
    inset: 0;
    z-index: 50;
    overflow: auto;
    background: var(--stage);
  }

  @media (max-width: 1099.98px) {
    .tagline {
      display: none;
    }
  }
</style>
