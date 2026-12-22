<!-- A pinned folder (01-02, 01-03): its name, path, profile and output, then its tree in
     the Finder way (D20): subfolders open in place and each level is read when opened, the
     columns Name, Modified and Last conversion, a convert button next to each file, and
     the detail of the chosen file under its line. The tree is read again when the window
     gets the focus and when the Convert tab is shown again. -->
<script lang="ts">
  import { untrack } from "svelte";

  import * as api from "$lib/api";
  import { fileName, inputFormat } from "$lib/convert";
  import { t, uiLanguage } from "$lib/i18n/current.svelte";
  import { findProfile } from "$lib/profiles.svelte";
  import { defaultProfileId, folderName, openFromHome, profileOf, themeLabel } from "$lib/pinned.svelte";
  import { appSettings } from "$lib/settings.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import FileDetail from "./FileDetail.svelte";
  import FormatTag from "./FormatTag.svelte";
  import { folderFormats, folderParts, formatName, profileLabel, shortWhen, statusText, statusTone } from "./home";
  import { FolderTree, type TreeRow } from "./tree.svelte";
  import { homeView } from "./view.svelte";

  interface Props {
    folder: api.PinnedFolder;
    /** The Convert tab is the one shown. */
    active: boolean;
  }

  let { folder, active }: Props = $props();

  // One tree per folder: the home page shows each folder in its own view (`{#key}`), and
  // a reloaded pinned folder (same path, new object) keeps its tree and what is open.
  const tree = new FolderTree(
    untrack(() => folder.path),
    api.listFolder,
  );
  let selected = $state<string | null>(null);
  let focused = $state<string | null>(null);
  /** The lines of the tree by path, for the keyboard: bound, never read by the page. */
  const lines: Record<string, HTMLElement | null> = {};

  // Read when shown, then each time the home page reads its lists again (window focus, the
  // Convert tab shown again, a PDF retried).
  $effect(() => {
    void homeView.reads;
    if (active) untrack(() => void tree.refresh());
  });

  const root = $derived(tree.listings.get(folder.path));
  const rows = $derived(tree.rows);

  // A line that left the tree (folder closed, file gone) is forgotten, not kept as `null`.
  $effect(() => {
    const shown = new Set(rows.map((row) => row.item.path));
    untrack(() => {
      for (const path of Object.keys(lines)) if (!shown.has(path)) delete lines[path];
    });
  });
  const current = $derived(focused ?? selected ?? rows[0]?.item.path ?? null);
  const profile = $derived(profileOf(folder));

  /** The profile line of the header: the profile's name, and its full title for the tooltip. */
  const profileLine = $derived.by(() => {
    if (!profile) {
      const id = defaultProfileId();
      const label = profileLabel(findProfile(id), id);
      const general = ` · ${t("home.generalSetting")}`;
      return { name: label.name + general, title: label.title + general };
    }
    return profile.theme ? themeLabel(profile.id) : profileLabel(findProfile(profile.id), profile.id);
  });

  /** What the folder's profile or theme can make: the header names only those formats. */
  const parts = $derived(folderParts(profile, findProfile(profile?.id ?? defaultProfileId())));

  /** The output line of the header: the formats, then where they go. */
  function outputLine(): string {
    const formats = folderFormats(appSettings.settings.default_formats, parts)
      .map((format) => formatName(format, uiLanguage()))
      .join(" + ");
    const general = appSettings.settings.output_folder;
    const where =
      folder.output.kind === "folder"
        ? folder.output.path
        : folder.output.kind === "general" && general
          ? general
          : t("home.sameFolder");
    return `${formats} · ${where}`;
  }

  function status(item: api.FolderItem): string {
    const text = statusText(item.conversion, uiLanguage(), item.source);
    return t(text.key, text.params);
  }

  function choose(row: TreeRow) {
    if (row.item.folder) void tree.toggle(row.item.path);
    else selected = selected === row.item.path ? null : row.item.path;
  }

  function convert(item: api.FolderItem) {
    void openFromHome(item.path);
  }

  function focus(path: string | undefined) {
    if (!path) return;
    focused = path;
    lines[path]?.focus();
  }

  /** Focuses the first line inside the open folder `row`, if it has one. */
  function focusFirstChild(row: TreeRow, index: number) {
    const next = rows[index + 1];
    if (next?.parent === row.item.path) focus(next.item.path);
  }

  /** Up and Down move, Right opens or goes in, Left closes or goes up, Home and End jump, Enter chooses. */
  function onkeydown(event: KeyboardEvent, row: TreeRow, index: number) {
    // Keys pressed on the buttons of a line or of the detail are theirs.
    if (event.target !== event.currentTarget) return;
    const open = row.item.folder && tree.expanded.has(row.item.path);
    switch (event.key) {
      case "ArrowDown":
        focus(rows[index + 1]?.item.path);
        break;
      case "ArrowUp":
        focus(rows[index - 1]?.item.path);
        break;
      case "Home":
        focus(rows[0]?.item.path);
        break;
      case "End":
        focus(rows[rows.length - 1]?.item.path);
        break;
      case "ArrowRight":
        if (open) focusFirstChild(row, index);
        else if (row.item.folder) void tree.open(row.item.path);
        break;
      case "ArrowLeft":
        if (open) tree.close(row.item.path);
        else if (row.parent !== folder.path) focus(row.parent);
        break;
      case "Enter":
      case " ":
        choose(row);
        break;
      default:
        return;
    }
    event.preventDefault();
  }

</script>

<header class="head">
  <div class="title">
    <p class="eyebrow"><Icon name="pin" size={12} />{t("home.pinnedFolder")}</p>
    <h2 class="name" title={folderName(folder.path)}>{folderName(folder.path)}</h2>
    <p class="path mono" title={folder.path}>{folder.path}</p>
  </div>
  <dl class="meta">
    <dt>{t("home.profile")}</dt>
    <dd title={profileLine.title}>{profileLine.name}</dd>
    <dt>{t("home.output")}</dt>
    <dd>{outputLine()}</dd>
  </dl>
</header>

<div class="body">
  {#if !root}
    <p class="loading"><Spinner label={t("tree.loading")} /></p>
  {:else if root.access === "unreachable"}
    <Banner tone="warn">{t("home.folderUnavailable")}</Banner>
  {:else if root.access === "denied"}
    <Banner tone="warn">{t("home.folderDenied")}</Banner>
  {:else if root.items.length === 0}
    <p class="empty">{t("home.folderEmpty")}</p>
  {:else}
    <div class="line columns" aria-hidden="true">
      <span>{t("home.name")}</span>
      <span class="when">{t("home.modifiedColumn")}</span>
      <span>{t("home.lastConversion")}</span>
    </div>
    <ul class="tree" role="tree" aria-label={t("home.folderContent", { name: folderName(folder.path) })}>
      {#each rows as row, index (row.item.path)}
        {@const item = row.item}
        {@const open = item.folder && tree.expanded.has(item.path)}
        {@const listing = item.folder ? tree.listings.get(item.path) : undefined}
        <li
          bind:this={lines[item.path]}
          class="item level-{Math.min(row.level, 6)}"
          class:selected={item.path === selected}
          role="treeitem"
          aria-level={row.level + 1}
          aria-expanded={item.folder ? open : undefined}
          aria-selected={item.path === selected}
          tabindex={item.path === current ? 0 : -1}
          onfocus={(event) => {
            if (event.target === event.currentTarget) focused = item.path;
          }}
          onkeydown={(event) => onkeydown(event, row, index)}
        >
          <!-- The keyboard acts on the line, in `onkeydown`. -->
          <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
          <div class="line" onclick={() => choose(row)}>
            <span class="name-cell">
              {#if item.folder}
                <span class="twisty" class:open><Icon name="chevron-right" size={12} /></span>
                <span class="folder-icon"><Icon name="folder" /></span>
              {:else}
                <FormatTag format={inputFormat(item.path) ?? "md"} />
              {/if}
              <span class="file-name">{item.name}</span>
              {#if !item.folder}
                <span class="convert">
                  <IconButton
                    icon="refresh"
                    size="small"
                    label={t("home.convertFile", { name: fileName(item.path) })}
                    onclick={(event) => {
                      event.stopPropagation();
                      convert(item);
                    }}
                  />
                </span>
              {/if}
              {#if tree.loading.has(item.path)}<Spinner label={t("tree.loading")} />{/if}
            </span>
            <span class="when modified">{item.modified ? shortWhen(item.modified, Date.now(), uiLanguage()) : ""}</span>
            {#if item.folder}
              <span class="note">
                {#if open && listing && listing.access !== "available"}
                  {t(listing.access === "denied" ? "home.denied" : "home.unavailable")}
                {/if}
              </span>
            {:else}
              {@const stateText = status(item)}
              <span class="status {statusTone(item.conversion)}" title={stateText}><span class="state">{stateText}</span></span>
            {/if}
          </div>
          {#if item.path === selected}
            <FileDetail {item} folderProfile={profile} />
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    justify-content: space-between;
    gap: 12px 24px;
    padding: 16px 24px 14px;
    border-bottom: 1px solid var(--rule);
  }

  .title {
    flex: 1 1 0;
    min-width: 0;
  }

  p {
    margin: 0;
  }

  .eyebrow {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--jade);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.16em;
    text-transform: uppercase;
  }

  /* At most two lines, so that the tree keeps the height. */
  .name {
    display: -webkit-box;
    margin: 4px 0 2px;
    overflow: hidden;
    color: var(--title);
    font-size: 20px;
    font-weight: 600;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .path {
    overflow: hidden;
    color: var(--muted);
    font-size: 11px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    display: grid;
    flex: none;
    grid-template-columns: auto minmax(0, auto);
    gap: 4px 14px;
    max-width: 340px;
    margin: 0;
    font-size: 12.5px;
  }

  .meta dt {
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.14em;
    line-height: 18px;
    text-transform: uppercase;
  }

  .meta dd {
    margin: 0;
    overflow: hidden;
    color: var(--ink);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .body {
    padding: 2px 12px 8px;
  }

  .loading,
  .empty {
    padding: 18px 12px;
    color: var(--muted);
    font-size: 13px;
  }

  .body :global(.banner) {
    margin: 12px 0;
  }

  .tree {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .line {
    display: grid;
    grid-template-columns: var(--files-cols);
    align-items: center;
    gap: 16px;
    min-height: 38px;
    padding: 0 12px;
    cursor: pointer;
  }

  /* The last column of the design holds the convert button, next to the name here. */
  .line > :last-child {
    grid-column: span 2;
  }

  .columns > span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .columns {
    min-height: 34px;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    cursor: default;
  }

  .item {
    border-top: 1px solid var(--rule);
    border-radius: 0;
  }

  .item:hover > .line,
  .item.selected {
    border-radius: 8px;
    background: var(--hover);
  }

  .item:focus-visible {
    outline-offset: -2px;
  }

  .level-1 .name-cell { padding-left: 18px; }
  .level-2 .name-cell { padding-left: 36px; }
  .level-3 .name-cell { padding-left: 54px; }
  .level-4 .name-cell { padding-left: 72px; }
  .level-5 .name-cell { padding-left: 90px; }
  .level-6 .name-cell { padding-left: 108px; }

  .name-cell {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  /* No transition: WebKit holds transitions while the window is in the background, which
     left an opened subfolder's chevron pointing right. */
  .twisty {
    display: grid;
    flex: none;
    place-items: center;
    width: 14px;
    color: var(--muted);
  }

  .twisty.open {
    transform: rotate(90deg);
  }

  .folder-icon {
    display: grid;
    color: var(--jade);
  }

  /* Wrapped, never cut: names that differ only at the end, such as `draft-1.md` and
     `draft-2.md`, stay apart in a narrow column. */
  .file-name {
    min-width: 0;
    color: var(--head);
    font-size: 13.5px;
    font-weight: 500;
    overflow-wrap: anywhere;
  }

  .modified,
  .note {
    color: var(--muted);
    font-size: 12.5px;
    white-space: nowrap;
  }

  .note {
    color: var(--warn);
  }

  .status {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
    overflow: hidden;
    color: var(--muted);
    font-size: 12.5px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .state {
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .status::before {
    content: "";
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--line-in);
  }

  .status.ok::before {
    background: var(--jade);
  }

  .status.changed {
    color: var(--ink);
  }

  .status.changed::before {
    background: var(--warn);
  }

  /* T0: no Modified column, as in the design at 900 px; the state column and the indent
     give way, so that the name keeps most of the line. */
  @media (max-width: 1099.98px) {
    .line {
      grid-template-columns: minmax(0, 1fr) minmax(0, 30%);
      gap: 12px;
    }

    .line > :last-child {
      grid-column: auto;
    }

    .level-1 .name-cell { padding-left: 12px; }
    .level-2 .name-cell { padding-left: 24px; }
    .level-3 .name-cell { padding-left: 36px; }
    .level-4 .name-cell { padding-left: 48px; }
    .level-5 .name-cell { padding-left: 60px; }
    .level-6 .name-cell { padding-left: 72px; }

    .when,
    .meta {
      display: none;
    }

    .head {
      padding: 12px 18px;
    }
  }
</style>
