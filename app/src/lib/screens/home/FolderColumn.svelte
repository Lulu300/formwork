<!-- The folder column of the home page: Home, the pinned folders (a section that folds,
     each folder with its files and a badge of the files modified since their conversion),
     and "Pin a folder…". -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import { folderName, pinned } from "#lib/pinned.svelte.ts";
  import { plural } from "#lib/screens/profiles/shared.ts";
  import Icon from "#lib/ui/Icon.svelte";
  import { homeView } from "./view.svelte";

  interface Props {
    /** Asks for a folder to pin. */
    onpin: () => void;
  }

  let { onpin }: Props = $props();

  const modified = $derived(
    pinned.folders.reduce((sum, folder) => sum + (pinned.states[folder.path]?.modified ?? 0), 0),
  );

  /** The line under a folder name: its files, or why it cannot be read. */
  function note(path: string): string {
    const state = pinned.states[path];
    if (!state) return "";
    if (state.access === "unreachable") return t("home.unavailable");
    if (state.access === "denied") return t("home.denied");
    return plural(state.files, "home.filesOne", "home.filesOther");
  }
</script>

<nav class="column" aria-label={t("home.folders")}>
  <button
    type="button"
    class="place"
    class:selected={homeView.place === null}
    aria-current={homeView.place === null ? "page" : undefined}
    onclick={() => (homeView.place = null)}
  >
    <Icon name="home" />
    <span class="texts">
      <span class="name">{t("home.home")}</span>
      <span class="note mono">{t("home.homeHint")}</span>
    </span>
  </button>

  <button
    type="button"
    class="section"
    aria-expanded={homeView.pinnedOpen}
    onclick={() => (homeView.pinnedOpen = !homeView.pinnedOpen)}
  >
    <span class="twisty" class:open={homeView.pinnedOpen}><Icon name="chevron-right" size={12} /></span>
    {t("home.pinned")}
    {#if !homeView.pinnedOpen && modified > 0}
      <span class="count" title={plural(modified, "home.modifiedOne", "home.modifiedOther")}>{modified}</span>
    {/if}
  </button>

  {#if homeView.pinnedOpen}
    <ul>
      {#each pinned.folders as folder (folder.path)}
        {@const state = pinned.states[folder.path]}
        <li>
          <button
            type="button"
            class="place"
            class:selected={homeView.place === folder.path}
            class:unavailable={state && state.access !== "available"}
            aria-current={homeView.place === folder.path ? "page" : undefined}
            title={folder.path}
            onclick={() => (homeView.place = folder.path)}
          >
            <Icon name="folder" />
            <span class="texts">
              <span class="name">{folderName(folder.path)}</span>
              <span class="note mono">{note(folder.path)}</span>
            </span>
            {#if state && state.modified > 0}
              <span class="count" title={plural(state.modified, "home.modifiedOne", "home.modifiedOther")}>
                {state.modified}
              </span>
            {/if}
          </button>
        </li>
      {/each}
    </ul>
    <button type="button" class="add" onclick={onpin}>
      <Icon name="plus" size={14} />
      {t("home.pinFolder")}
    </button>
  {/if}
</nav>

<style>
  .column {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-height: 0;
    padding: calc(18px * var(--short)) 14px 16px;
    overflow: auto;
    background: var(--bg);
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .place {
    display: flex;
    align-items: center;
    gap: 11px;
    width: 100%;
    padding: 9px 10px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--muted);
    text-align: left;
    cursor: pointer;
  }

  .place:hover {
    background: var(--hover);
  }

  .place.selected {
    background: var(--card);
    box-shadow: 0 0 0 1px var(--card-edge);
    color: var(--jade);
  }

  .texts {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
  }

  .name {
    overflow: hidden;
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .note {
    overflow: hidden;
    color: var(--muted);
    font-size: 11px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .unavailable .note {
    color: var(--warn);
  }

  .section {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 12px 0 4px;
    padding: 6px 4px 0;
    border: 0;
    border-top: 1px solid var(--rule);
    background: none;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
    cursor: pointer;
  }

  /* No transition: WebKit holds transitions while the window is in the background, which
     left the chevron pointing the old way. */
  .twisty {
    display: grid;
    place-items: center;
  }

  .twisty.open {
    transform: rotate(90deg);
  }

  .count {
    flex: none;
    min-width: 20px;
    height: 20px;
    margin-left: auto;
    padding: 0 6px;
    border-radius: 10px;
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--warn) 40%, transparent);
    color: var(--warn);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0;
    line-height: 20px;
    text-align: center;
  }

  .add {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 10px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--jade);
    font-size: 12.5px;
    font-weight: 600;
    cursor: pointer;
  }

  .add:hover {
    background: var(--hover);
  }

  /* T0: the folder name alone, as in the design at 900 px, unless it cannot be read. */
  @media (max-width: 1099.98px) {
    .place:not(.unavailable) .note {
      display: none;
    }
  }
</style>
