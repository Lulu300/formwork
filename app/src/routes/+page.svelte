<!-- The app shell (SPEC §14): the header and the Convert, Profiles and Settings tabs.
     The three screens stay mounted, so switching tabs keeps what each one shows. -->
<script lang="ts">
  import { onMount } from "svelte";

  import * as api from "$lib/api";
  import type { MessageKey } from "$lib/i18n";
  import { t } from "$lib/i18n/current.svelte";
  import { reloadProfiles } from "$lib/profiles.svelte";
  import ConvertScreen from "$lib/screens/ConvertScreen.svelte";
  import ProfilesScreen from "$lib/screens/ProfilesScreen.svelte";
  import SettingsScreen from "$lib/screens/SettingsScreen.svelte";
  import { applyLanguage, loadSettings } from "$lib/settings.svelte";

  type Tab = "convert" | "profiles" | "settings";

  const TABS: { id: Tab; label: MessageKey }[] = [
    { id: "convert", label: "tabs.convert" },
    { id: "profiles", label: "tabs.profiles" },
    { id: "settings", label: "tabs.settings" },
  ];

  let tab = $state<Tab>("convert");
  let error = $state<string | null>(null);

  // The settings first: they choose the UI language, which the profile notes come in.
  onMount(async () => {
    await loadSettings().catch(show);
    await applyLanguage().catch(show);
    await reloadProfiles().catch(show);
  });

  function show(failure: unknown) {
    error = t("error.prefix", { message: api.commandError(failure).message });
  }
</script>

<main>
  <header>
    <!-- The logo follows the OS theme by itself (a media query inside the SVG). -->
    <h1><img src="/brand/logo.svg" alt="Formwork" width="122" height="32" /></h1>
    <p>{t("app.tagline")}</p>
  </header>

  <div class="tabs" role="tablist">
    {#each TABS as { id, label } (id)}
      <button
        type="button"
        role="tab"
        id="tab-{id}"
        aria-selected={tab === id}
        aria-controls="panel-{id}"
        onclick={() => (tab = id)}
      >
        {t(label)}
      </button>
    {/each}
  </div>

  {#if error}
    <p class="error" role="alert">{error}</p>
  {/if}

  <div role="tabpanel" id="panel-convert" aria-labelledby="tab-convert" hidden={tab !== "convert"}>
    <ConvertScreen active={tab === "convert"} onshow={() => (tab = "convert")} />
  </div>
  <div role="tabpanel" id="panel-profiles" aria-labelledby="tab-profiles" hidden={tab !== "profiles"}>
    <ProfilesScreen />
  </div>
  <div role="tabpanel" id="panel-settings" aria-labelledby="tab-settings" hidden={tab !== "settings"}>
    <SettingsScreen active={tab === "settings"} />
  </div>
</main>

<style>
  main {
    max-width: 44rem;
    margin: 0 auto;
    padding: 1.5rem 1.5rem 2rem;
  }

  header h1 {
    margin: 0;
    line-height: 0;
  }

  header p {
    margin: 0.25rem 0 1rem;
    color: var(--muted);
  }

  .tabs {
    display: flex;
    gap: 0.25rem;
    margin-bottom: 1rem;
    border-bottom: 1px solid var(--border);
  }

  .tabs button {
    margin-bottom: -1px;
    border-color: transparent;
    border-radius: 6px 6px 0 0;
    background: transparent;
    color: var(--muted);
  }

  .tabs button[aria-selected="true"] {
    border-color: var(--border);
    border-bottom-color: var(--bg);
    background: var(--bg);
    color: var(--text);
    font-weight: 600;
  }
</style>
