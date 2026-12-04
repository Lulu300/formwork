<!-- The profile picker (02-01 to 02-03, 07-03, D19), full screen. In "use" mode it follows
     a file: its header, the language found in it, the profile preselected first (Enter or
     one click confirms it), then "Most used" and the groups. In "default" mode it chooses
     the Settings default profile; in "starter" mode, the profile and language of a new
     Markdown document. The organization of the top bar filters the cards.
     Keyboard: Tab, or the arrows between the covers; Enter picks; Escape closes. -->
<script lang="ts">
  import { tick, untrack } from "svelte";

  import type * as api from "$lib/api";
  import OrganizationBanner from "$lib/components/OrganizationBanner.svelte";
  import { fileName, folderOf } from "$lib/convert";
  import type { MessageKey } from "$lib/i18n";
  import { t } from "$lib/i18n/current.svelte";
  import { shownProfiles } from "$lib/organization.svelte";
  import type { GroupBy } from "$lib/profiles";
  import { findProfile, languageInText } from "$lib/profiles.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";
  import PickerCard from "./PickerCard.svelte";
  import { type Preselection, pickerGroups, variantFor } from "./picker";

  interface Props {
    /**
     * `use`: pick the profile of a file; `default`: pick the Settings default profile;
     * `starter`: pick the profile and language of a new Markdown document.
     */
    mode: "use" | "default" | "starter";
    /** The file the profile is for, in "use" mode. */
    file?: string;
    /** The language of the file, if known. */
    detected?: api.DetectedLanguage | null;
    /** The profile shown first, ready to confirm. */
    preselected?: Preselection | null;
    /** The profile in use, marked "Current" ("Default" in "default" mode). */
    current?: string | null;
    /** How often each profile was used, from the history (WP-38); no "Most used" without it. */
    mostUsed?: { id: string; count: number }[];
    /** Picks a profile in a language. */
    onpick: (id: string, lang: string) => void;
    onclose: () => void;
    /** "Change…" in the header: picks another file. */
    onchangefile?: () => void;
  }

  let { mode, file, detected = null, preselected = null, current = null, mostUsed, onpick, onclose, onchangefile }: Props =
    $props();

  let search = $state("");
  let groupBy = $state<GroupBy>("organization");
  /** Groups folded by the user, by key. */
  let folded = $state<Record<string, boolean>>({});
  let root = $state<HTMLElement>();
  let searchField = $state<HTMLInputElement>();

  const REASONS: Record<Preselection["reason"], MessageKey> = {
    file: "picker.fromFile",
    folder: "picker.fromFolder",
    default: "picker.fromDefault",
  };

  // The profile the file names stays listed whatever the organization (D23).
  const profiles = $derived(shownProfiles(preselected?.reason === "file" ? [preselected.id] : []));
  const groups = $derived(pickerGroups(profiles, { by: groupBy, search, mostUsed }));
  const first = $derived(preselected ? findProfile(preselected.id) : undefined);
  const language = $derived(detected ? languageInText(detected.lang) : null);
  const mark = $derived(t(mode === "default" ? "picker.markDefault" : "picker.markCurrent"));
  const title = $derived(
    t(
      mode === "default"
        ? "picker.titleDefault"
        : mode === "starter"
          ? "picker.titleStarter"
          : current
            ? "picker.titleChange"
            : "picker.title",
    ),
  );

  /** The variant a click on the card picks: the file's for the preselected profile, else the detected language's. */
  const langOf = (profile: api.ProfileFamily, wanted?: string) => variantFor(profile, detected?.lang, wanted);

  function groupName(group: (typeof groups)[number]): string {
    if (group.kind === "most-used") return t("picker.mostUsed");
    if (group.name === null) return t(groupBy === "organization" ? "profiles.noOrganization" : "profiles.noKind");
    return group.name;
  }

  // The preselected cover takes the focus, so Enter confirms it; else the search. Again
  // for each file, e.g. one picked with "Change…" while the picker is open.
  const preselectedId = $derived(preselected?.id);
  $effect(() => {
    void file;
    void preselectedId;
    const preselectedCard = untrack(() => first !== undefined);
    void tick().then(() => {
      const cover = root?.querySelector<HTMLElement>("[data-picker-card]");
      if (preselectedCard && cover) cover.focus();
      else searchField?.focus();
    });
  });

  /** The arrows move between the covers: across in reading order, up and down to the nearest cover. */
  function onkeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      onclose();
      return;
    }
    const target = event.target as HTMLElement;
    if (!target.matches("[data-picker-card]") || !root) return;
    const covers = [...root.querySelectorAll<HTMLElement>("[data-picker-card]")];
    const index = covers.indexOf(target);
    let next: HTMLElement | undefined;
    if (event.key === "ArrowRight") next = covers[index + 1];
    else if (event.key === "ArrowLeft") next = covers[index - 1];
    else if (event.key === "ArrowDown" || event.key === "ArrowUp") next = nearest(covers, target, event.key === "ArrowDown");
    if (!next) return;
    event.preventDefault();
    next.focus();
  }

  /** The cover of the next row below or above `from` whose centre is nearest. */
  function nearest(covers: HTMLElement[], from: HTMLElement, down: boolean): HTMLElement | undefined {
    const box = from.getBoundingClientRect();
    const rows = covers
      .map((cover) => ({ cover, box: cover.getBoundingClientRect() }))
      .filter((entry) => (down ? entry.box.top > box.bottom - 1 : entry.box.bottom < box.top + 1));
    if (rows.length === 0) return undefined;
    const rowTop = down ? Math.min(...rows.map((r) => r.box.top)) : Math.max(...rows.map((r) => r.box.top));
    const centre = box.left + box.width / 2;
    return rows
      .filter((entry) => Math.abs(entry.box.top - rowTop) < 2)
      .toSorted(
        (a, b) =>
          Math.abs(a.box.left + a.box.width / 2 - centre) - Math.abs(b.box.left + b.box.width / 2 - centre),
      )[0]?.cover;
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="picker" bind:this={root} aria-label={title} {onkeydown}>
  <header class="head">
    {#if file}
      <span class="file-icon"><Icon name="file" size={20} /></span>
      <div class="file">
        <p class="name" title={fileName(file)}>{fileName(file)}</p>
        <p class="path" title={file}>{folderOf(file)}</p>
      </div>
      {#if onchangefile}<Button onclick={onchangefile}>{t("picker.changeFile")}</Button>{/if}
    {:else}
      <p class="name">{t(mode === "starter" ? "starter.new" : "settings.profileHeading")}</p>
    {/if}
    <IconButton icon="close" label={t("dialog.close")} onclick={onclose} />
  </header>

  <div class="top">
    <h2>{title}</h2>
    <div class="tools">
      <label class="search">
        <span class="sr-only">{t("profiles.search")}</span>
        <Icon name="search" size={14} />
        <input bind:this={searchField} type="search" bind:value={search} placeholder={t("profiles.search")} />
      </label>
      <span class="caption" id="picker-group-by">{t("profiles.groupBy")}</span>
      <SegmentedControl
        options={[
          { value: "organization", label: t("profiles.byOrganization") },
          { value: "kind", label: t("profiles.byKind") },
        ]}
        bind:value={groupBy}
        labelledby="picker-group-by"
      />
      {#if mode === "use" && detected && language}
        <span class="detected">
          <Icon name="globe" size={15} />
          <b>{language.charAt(0).toLocaleUpperCase() + language.slice(1)}</b>
          <span class="source">
            {t(detected.source === "guess" ? "picker.guessed" : "picker.detected")}
          </span>
        </span>
      {/if}
    </div>
    <p class="hint">
      {#if mode === "default"}
        {t("picker.hintChooseDefault")}
      {:else if mode === "starter"}
        {t("picker.hintStarter")}
      {:else}
        {language ? t("picker.hint", { lang: language }) : t("picker.hintDefault")}
      {/if}
    </p>
  </div>

  <div class="body">
    <OrganizationBanner />

    {#if first && preselected && !search}
      <section class="group">
        <h3 class="label">{t(REASONS[preselected.reason])}</h3>
        <div class="grid">
          <PickerCard
            profile={first}
            lang={langOf(first, preselected.lang)}
            mark={first.id === current ? mark : undefined}
            whole={mode === "default"}
            onpick={(lang) => onpick(first.id, lang)}
          />
        </div>
      </section>
    {/if}

    {#each groups as group (group.key)}
      <section class="group">
        <h3>
          <button
            type="button"
            class="fold"
            aria-expanded={!folded[group.key]}
            onclick={() => (folded = { ...folded, [group.key]: !folded[group.key] })}
          >
            <span class="chevron" class:closed={folded[group.key]}><Icon name="chevron" size={14} /></span>
            {groupName(group)}
            <span class="count">{group.profiles.length}</span>
          </button>
        </h3>
        {#if !folded[group.key]}
          <div class="grid">
            {#each group.profiles as profile (profile.id)}
              <PickerCard
                {profile}
                lang={langOf(profile)}
                mark={profile.id === current ? mark : undefined}
                whole={mode === "default"}
                onpick={(lang) => onpick(profile.id, lang)}
              />
            {/each}
          </div>
        {/if}
      </section>
    {:else}
      <p class="empty">{t(profiles.length ? "profiles.noMatch" : "profiles.empty")}</p>
    {/each}
  </div>
</section>

<style>
  .picker {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
    border-radius: var(--radius-card);
    background: var(--card);
    box-shadow: var(--shadow-card);
  }

  .head {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 15px 22px 14px 26px;
    border-bottom: 1px solid var(--rule);
  }

  .file-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 32px;
    height: 36px;
    border-radius: 5px;
    background: var(--pin);
    color: #fff;
  }

  .file {
    flex: 1;
    min-width: 0;
  }

  .name {
    flex: 1;
    margin: 0;
    color: var(--head);
    font-size: 17px;
    font-weight: 600;
  }

  .path {
    margin: 2px 0 0;
    overflow: hidden;
    color: var(--muted);
    font-family: var(--font-mono);
    font-size: 11.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .top {
    padding: 18px 26px 12px;
    border-bottom: 1px solid var(--rule);
  }

  h2 {
    margin: 0 0 12px;
    color: var(--title);
    font-size: 19px;
    font-weight: 600;
  }

  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 10px 18px;
  }

  .search {
    position: relative;
    display: flex;
    align-items: center;
    width: 240px;
    color: var(--muted);
  }

  .search :global(svg) {
    position: absolute;
    left: 10px;
  }

  .search input {
    padding-left: 30px;
  }

  .caption {
    margin-right: -8px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .detected {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
    color: var(--muted);
    font-size: 13px;
  }

  .detected > :global(svg) {
    color: var(--jade);
  }

  .detected b {
    color: var(--head);
    font-weight: 600;
  }

  .hint {
    margin: 10px 0 0;
    color: var(--muted);
    font-size: 12px;
  }

  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    padding: 12px 26px 16px;
    overflow: auto;
  }

  .group {
    padding-bottom: 12px;
    border-bottom: 1px solid var(--rule);
  }

  .group:last-child {
    border-bottom: 0;
  }

  h3 {
    margin: 0 0 10px;
    font-size: 14px;
    font-weight: 500;
  }

  h3.label {
    color: var(--title);
    font-weight: 600;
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
    font-size: 12px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(var(--picker-card), 1fr));
    gap: 12px 16px;
    padding: 2px 0 10px;
  }

  .empty {
    margin: 0;
    color: var(--muted);
    font-size: 13px;
  }

  @media (max-width: 1099.98px) {
    .head {
      padding: 12px 16px;
    }

    .top {
      padding: 12px 16px 10px;
    }

    .body {
      padding: 10px 16px 12px;
    }

    .search {
      flex: 1 1 160px;
      width: auto;
      min-width: 140px;
      max-width: 240px;
    }

    .caption,
    .source {
      display: none;
    }

    .grid {
      gap: 10px 12px;
    }
  }

  /* Short window (900 × 600, or a larger interface size): the head keeps one line for the
     file name and one row for the title and the tools, so the cards keep the height. */
  @media (max-height: 640px) {
    .file .name {
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    .top {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 8px 18px;
    }

    h2 {
      margin: 0;
      font-size: 17px;
    }

    .tools {
      flex: 1;
    }

    .hint {
      display: none;
    }
  }
</style>
