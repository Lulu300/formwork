<!-- The profile list (04-01): profiles grouped by organization or kind, with a search, an
     "Outputs" filter (V4-D12), a language filter, "Import…" and "New profile". The
     organization of the top bar narrows it (07-02); a filter on outputs says so in a
     banner. A profile file dropped here is imported. What it shows stays for the session
     (`listView`), across a visit to the editor too. -->
<script lang="ts">
  import LoadFailed from "$lib/ui/LoadFailed.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import * as api from "$lib/api";
  import OrganizationBanner from "$lib/components/OrganizationBanner.svelte";
  import { t } from "$lib/i18n/current.svelte";
  import { nav } from "$lib/nav.svelte";
  import { groupProfiles, languageCounts, languageName } from "$lib/profiles";
  import { shownProfiles } from "$lib/organization.svelte";
  import { outputsFilter } from "$lib/parts.svelte";
  import { importProfileFile, importProfiles, profileList } from "$lib/profiles.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import SearchField from "$lib/ui/SearchField.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";
  import Select from "$lib/ui/Select.svelte";
  import { deleteProfile, exportProfileFile, isProfileFile } from "./actions";
  import { drops, takeDrops } from "./drops.svelte";
  import { listView } from "./list-view.svelte";
  import { pickTemplate, startFrom } from "./inspect";
  import ProfileCard from "./ProfileCard.svelte";
  import { plural } from "./shared";

  let previewing = $state<api.ProfileFamily | null>(null);
  let deleting = $state<api.ProfileFamily | null>(null);
  let error = $state<string | null>(null);
  /** The template file being inspected. */
  let inspecting = $state<string | null>(null);

  const profiles = $derived(listView.withOutputs(shownProfiles()));
  const [bannerBefore, bannerAfter] = $derived(
    t("profiles.outputsBanner").split("{part}"),
  );
  const groups = $derived(listView.groups(profiles));
  const lang = $derived(listView.languageIn(profiles));
  const organizations = $derived(groupProfiles(profiles, "organization").filter((g) => g.name).length);
  const languageOptions = $derived([
    { value: "", label: t("profiles.allLanguages") },
    ...languageCounts(profiles).map(({ lang: code, count }) => ({
      value: code,
      label: languageName(code),
      hint: String(count),
    })),
  ]);

  $effect(() =>
    takeDrops((paths) => {
      const file = paths.find(isProfileFile);
      if (file) void importProfiles(file);
      else error = t("profiles.dropProfile");
    }),
  );

  async function attempt(action: () => Promise<void>) {
    error = null;
    try {
      await action();
    } catch (e) {
      error = t("error.prefix", { message: api.commandError(e).message });
    }
  }

  /** Asks for a template file and opens its inspection. */
  async function inspect() {
    const file = await pickTemplate();
    if (file) inspecting = file;
  }

  /** Leaves the inspection for a new profile that starts from its file. */
  function createFrom(file: string) {
    inspecting = null;
    startFrom(file);
    void nav.push({ name: "profile", id: null }, "profiles");
  }

  const edit = (profile: api.ProfileFamily) => nav.push({ name: "profile", id: profile.id }, "profiles");

  /** Leaves the preview window for the editor of the profile it shows. */
  function editPreviewed() {
    const shown = previewing;
    previewing = null;
    if (shown) void edit(shown);
  }

  const groupKey = (name: string | null) => name ?? "";
  const groupName = (name: string | null) =>
    name ?? t(listView.groupBy === "organization" ? "profiles.noOrganization" : "profiles.noKind");
</script>

<div class="screen" {@attach listView.keepScroll}>
  <section class="card" class:dragging={drops.dragging}>
    <header class="head">
      <div>
        <h2>{t("tabs.profiles")}</h2>
        <p class="sub">
          {t("profiles.summary", {
            profiles: plural(profiles.length, "profiles.countOne", "profiles.countOther"),
            organizations: plural(organizations, "profiles.organizationsOne", "profiles.organizationsOther"),
          })}
        </p>
      </div>
      <div class="buttons">
        <Button onclick={() => attempt(inspect)}>{t("inspect.button")}</Button>
        <Button onclick={() => attempt(async () => void (await importProfileFile()))}>
          {t("profiles.import")}
        </Button>
        <Button variant="primary" onclick={() => nav.push({ name: "profile", id: null }, "profiles")}>
          <Icon name="plus" size={14} />{t("profiles.new")}
        </Button>
      </div>
    </header>

    <div class="toolbar">
      <div class="search">
        <SearchField bind:value={listView.search} label={t("profiles.search")} />
      </div>
      <span class="caption" id="group-by">{t("profiles.groupBy")}</span>
      <SegmentedControl
        options={[
          { value: "organization", label: t("profiles.byOrganization") },
          { value: "kind", label: t("profiles.byKind") },
        ]}
        bind:value={listView.groupBy}
        labelledby="group-by"
      />
      <span class="caption" id="outputs-filter">{t("parts.filter")}</span>
      <SegmentedControl
        options={[
          { value: "all", label: t("parts.all") },
          { value: "word", label: t("parts.word") },
          { value: "theme", label: t("parts.theme") },
        ]}
        bind:value={outputsFilter.value}
        labelledby="outputs-filter"
      />
      <span class="spacer"></span>
      <span class="caption" id="language-filter">{t("profiles.language")}</span>
      <div class="language">
        <Select
          options={languageOptions}
          value={lang}
          onchange={(code) => (listView.lang = code)}
          labelledby="language-filter"
        />
      </div>
    </div>

    <OrganizationBanner />
    {#if outputsFilter.value !== "all"}
      <div class="banner" role="status">
        <Icon name="info" size={15} />
        <span>
          {bannerBefore}<b>{t(outputsFilter.value === "theme" ? "profiles.aTheme" : "profiles.wordTemplates")}</b>{bannerAfter}
        </span>
        <button type="button" class="link" onclick={() => (outputsFilter.value = "all")}>{t("profiles.showAll")}</button>
      </div>
    {/if}
    {#if error}<Banner tone="error">{error}</Banner>{/if}

    {#each groups as group (groupKey(group.name))}
      {@const key = groupKey(group.name)}
      <section class="group">
        <h3>
          <button
            type="button"
            class="fold"
            aria-expanded={!listView.folded[key]}
            onclick={() => (listView.folded = { ...listView.folded, [key]: !listView.folded[key] })}
          >
            <span class="chevron" class:closed={listView.folded[key]}><Icon name="chevron" size={14} /></span>
            {groupName(group.name)}
            <span class="count">{group.profiles.length}</span>
          </button>
        </h3>
        {#if !listView.folded[key]}
          <div class="grid">
            {#each group.profiles as profile (profile.id)}
              <ProfileCard
                {profile}
                onpreview={() => (previewing = profile)}
                onedit={() => edit(profile)}
                onexport={() => attempt(() => exportProfileFile(profile))}
                ondelete={() => (deleting = profile)}
              />
            {/each}
          </div>
        {/if}
      </section>
    {:else}
      <p class="empty">{t(profiles.length ? "profiles.noMatch" : "profiles.empty")}</p>
    {/each}

    {#each profileList.notes as note, index (index)}
      <p class="note">{note}</p>
    {/each}
  </section>
</div>

{#if previewing}
  {@const profile = previewing}
  {#await import("./PreviewWindow.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: PreviewWindow }}
    <PreviewWindow
      {profile}
      onclose={() => (previewing = null)}
      onedit={editPreviewed}
      onexport={() => attempt(() => exportProfileFile(profile))}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if inspecting}
  {#await import("./InspectDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: InspectDialog }}
    {#key inspecting}
      <InspectDialog file={inspecting} oncreate={createFrom} onclose={() => (inspecting = null)} />
    {/key}
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if deleting}
  {@const profile = deleting}
  {#await import("./DeleteDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: DeleteDialog }}
    <DeleteDialog
      {profile}
      ondelete={() => attempt(() => deleteProfile(profile))}
      onexport={() => attempt(() => exportProfileFile(profile))}
      onclose={() => (deleting = null)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 18px 20px 20px;
    border-radius: var(--radius-card);
    background: var(--card);
    box-shadow: var(--shadow-card);
  }

  .card.dragging {
    box-shadow: inset 0 0 0 1.5px var(--jade), var(--shadow-card);
  }

  .head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 12px;
  }

  h2 {
    margin: 0;
    font-size: 19px;
  }

  .sub {
    margin: 2px 0 0;
    color: var(--muted);
    font-size: 12.5px;
  }

  .buttons {
    display: flex;
    gap: 8px;
  }

  .toolbar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    padding-bottom: 12px;
    border-bottom: 1px solid var(--rule);
  }

  .search {
    width: 220px;
  }

  .caption {
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .spacer {
    flex: 1;
  }

  /* As the organization banner: what narrows the list, and the way back to every profile. */
  .banner {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 10px;
    padding: 9px 12px;
    border-radius: 9px;
    background: var(--stage);
    box-shadow: inset 0 0 0 1px var(--rule);
    color: var(--ink);
    font-size: 12.5px;
  }

  .banner > :global(svg) {
    color: var(--jade);
  }

  .banner b {
    color: var(--title);
  }

  .link {
    margin-left: auto;
    padding: 0;
    border: 0;
    background: none;
    color: var(--link);
    font-size: 12.5px;
    font-weight: 600;
    text-decoration: underline;
    text-decoration-color: var(--line-in);
    text-underline-offset: 3px;
    cursor: pointer;
  }

  .language {
    width: 200px;
  }

  .group {
    padding-bottom: 14px;
    border-bottom: 1px solid var(--rule);
  }

  .group:last-of-type {
    border-bottom: 0;
  }

  h3 {
    margin: 0 0 10px;
    font-size: 14px;
    font-weight: 500;
  }

  .fold {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 2px 0;
    border: 0;
    background: none;
    color: var(--head);
    cursor: pointer;
  }

  .chevron {
    display: inline-flex;
    transition: transform 0.12s;
  }

  .chevron.closed {
    transform: rotate(-90deg);
  }

  .count {
    color: var(--muted);
    font-size: 12.5px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(var(--list-card), 100%), var(--list-card)));
    gap: 18px 16px;
  }

  .empty,
  .note {
    margin: 0;
    color: var(--muted);
    font-size: 13px;
    overflow-wrap: anywhere;
  }

  @media (max-width: 1099.98px) {
    .search {
      flex: 1 1 160px;
      width: auto;
      min-width: 140px;
      max-width: 240px;
    }

    .spacer,
    #language-filter,
    #outputs-filter {
      display: none;
    }
  }
</style>
