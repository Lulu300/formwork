<!-- The home page of the Convert tab (01-01 to 01-08): the folder column on the side the
     settings choose, then one card with the drop zone and the recent files, or with a
     pinned folder. A dropped or chosen Markdown or Word file opens through `openFile`; a
     dropped folder is pinned; another file gets a message. "New Markdown document" picks a
     profile and writes a starter (SPEC §6.2). The lists are read again when
     the window gets the focus, when a pinned folder changes and when the Convert tab is shown
     again. -->
<script lang="ts">
  import LoadFailed from "#lib/ui/LoadFailed.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import { open as chooseFile } from "@tauri-apps/plugin-dialog";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { onMount, untrack } from "svelte";

  import type { Conversion } from "#lib/api/home.ts";
  import * as eventsApi from "#lib/api/events.ts";
  import * as homeApi from "#lib/api/home.ts";
  import * as resultsApi from "#lib/api/results.ts";
  import { INPUT_EXTENSIONS, fileName, inputFormat } from "#lib/convert.ts";
  import { MOST_RECENTS, history } from "#lib/history.svelte.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { nav } from "#lib/nav.svelte.ts";
  import { openFromHome, pinned } from "#lib/pinned.svelte.ts";
  import { showFailure } from "#lib/screens/settings/save.svelte.ts";
  import { appSettings } from "#lib/settings.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import DropZone from "#lib/ui/DropZone.svelte";
  import { windowOpen } from "#lib/ui/Modal.svelte";
  import { showToast } from "#lib/ui/toasts.svelte.ts";
  import { pickerHooks } from "#lib/work.svelte.ts";
  import FolderColumn from "./FolderColumn.svelte";
  import RecentList from "./RecentList.svelte";
  import { oneAtATime } from "./home";
  import { columnShown, homeView, readAgain } from "./view.svelte";

  interface Props {
    /** The Convert tab is the one shown. */
    active: boolean;
  }

  let { active }: Props = $props();

  let dragging = $state(false);
  let pinning = $state(false);
  let pinPath = $state("");
  let missing = $state(false);
  let missingPath = $state("");

  const column = $derived(columnShown());
  /** The pinned folder shown; Home when the column is hidden or the folder was unpinned. */
  const folder = $derived(
    column ? pinned.folders.find((pinnedFolder) => pinnedFolder.path === homeView.place) : undefined,
  );

  // One read of the lists at a time, however many reasons to read come at once: the history
  // and the pinned folders come from one snapshot, which reads each file once.
  const readLists = oneAtATime(async () => {
    const snapshot = await homeApi.homeSnapshot(MOST_RECENTS);
    history.recents = snapshot.recents;
    history.uses = snapshot.uses;
    pinned.folders = snapshot.folders;
    pinned.states = Object.fromEntries(snapshot.states.map((state) => [state.path, state]));
  });

  // The lists are read again on window focus and when the Convert tab shows the home page
  // again, not on each place chosen in the column: the folder view reads its own listing.
  $effect(() => {
    void homeView.reads;
    if (!active) return;
    untrack(() => {
      void readLists().catch(showFailure);
    });
  });

  onMount(() => {
    homeView.shown = true;
    // Not on the first focus, when the window shows right after mount: the mount effect
    // above already reads the lists once.
    const stopFocus = eventsApi.onFocusBack(readAgain);
    // The pinned folders also tell when their files change (`watch:pinned`); the focus
    // stays the fallback for folders that give no events.
    const stopPinned = eventsApi.onPinnedChanged(readAgain);
    return () => {
      homeView.shown = false;
      void stopFocus.then((stop) => stop());
      void stopPinned.then((stop) => stop());
    };
  });

  // Files dropped on the window open on this screen while the Convert tab is shown; the
  // other tabs take their own drops.
  $effect(() => {
    if (!active) return;
    const stopDrops = getCurrentWebview().onDragDropEvent(({ payload }) => {
      // An open window keeps the screen it is on.
      if (windowOpen()) {
        dragging = false;
        return;
      }
      if (payload.type === "enter" || payload.type === "over") {
        dragging = true;
        return;
      }
      dragging = false;
      if (payload.type === "drop") {
        nav.showTab("convert");
        void dropped(payload.paths);
      }
    });
    return () => {
      dragging = false;
      void stopDrops.then((stop) => stop());
    };
  });

  /** Opens a Markdown or Word file, with the profile and output of the pinned folder holding it. */
  function openInput(path: string) {
    void openFromHome(path);
  }

  async function dropped(paths: string[]) {
    if (paths.length !== 1) {
      showToast({ message: t("file.oneAtATime"), tone: "error" });
      return;
    }
    const [path] = paths;
    if (inputFormat(path)) openInput(path);
    else if (await homeApi.isFolder(path).catch(() => false)) pinOrShow(path);
    else showToast({ message: t("home.unsupported", { name: fileName(path) }), tone: "error" });
  }

  /** Shows a pinned folder, or asks how to pin a new one. */
  function pinOrShow(path: string) {
    if (pinned.folders.some((pinnedFolder) => pinnedFolder.path === path)) {
      homeView.column = true;
      homeView.place = path;
      return;
    }
    pinPath = path;
    pinning = true;
  }

  async function pickFile() {
    const path = await chooseFile({
      multiple: false,
      directory: false,
      filters: [{ name: t("file.filter"), extensions: INPUT_EXTENSIONS }],
    });
    if (path) openInput(path);
  }

  async function pickFolder() {
    const path = await chooseFile({ multiple: false, directory: true });
    if (path) pinOrShow(path);
  }

  /** Picks a profile and a language, then writes a Markdown starter, in the pinned folder shown if any. */
  async function startDocument() {
    const into = folder?.path;
    const [{ default: PickerScreen }, { newMarkdownDocument }] = await Promise.all([
      import("#lib/screens/picker/PickerScreen.svelte"),
      import("#lib/screens/profiles/actions.ts"),
    ]);
    nav.openOverlay(PickerScreen, {
      mode: "starter" as const,
      mostUsed: pickerHooks.mostUsed(),
      onpick: (id: string, lang: string) => {
        nav.closeOverlay();
        newMarkdownDocument(id, lang, into).catch((e) =>
          showToast({ tone: "error", message: resultsApi.commandError(e).message }),
        );
      },
      onclose: () => nav.closeOverlay(),
    });
  }

  function openRecent(conversion: Conversion) {
    if (conversion.status === "missing") {
      missingPath = conversion.input;
      missing = true;
    } else openInput(conversion.input);
  }
</script>

<div class="home" class:right={appSettings.settings.folder_column === "right"} class:simple={!column}>
  {#if column}
    <FolderColumn onpin={pickFolder} />
  {/if}
  <div class="stage">
    <div class="card">
      <div class="drop" class:compact={folder !== undefined}>
        <DropZone
          dragging={dragging && active}
          compact={folder !== undefined}
          title={t("home.dropTitle")}
          hint={t("home.dropHint")}
        >
          <Button variant="primary" onclick={pickFile}>{t("file.choose")}</Button>
          <Button onclick={startDocument}>{t("starter.new")}</Button>
        </DropZone>
      </div>
      {#if folder}
        {#await import("./FolderView.svelte")}
          <Spinner label={t("editor.loading")} />
        {:then { default: FolderView }}
          {#key folder.path}
            <FolderView {folder} {active} />
          {/key}
        {:catch}
          <LoadFailed />
        {/await}
      {:else}
        <div class="recent">
          <RecentList onopen={openRecent} />
        </div>
      {/if}
    </div>
  </div>
</div>

{#if pinning}
  {#await import("./PinDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: PinDialog }}
    <PinDialog
      bind:open={pinning}
      path={pinPath}
      onsaved={() => {
        homeView.column = true;
        homeView.place = pinPath;
      }}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}
{#if missing}
  {#await import("./MissingDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: MissingDialog }}
    <MissingDialog bind:open={missing} path={missingPath} />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

<style>
  .home {
    display: grid;
    grid-template-columns: var(--folder-col) minmax(0, 1fr);
    height: 100%;
  }

  .home.right {
    grid-template-columns: minmax(0, 1fr) var(--folder-col);
  }

  .home.right > :global(.column) {
    order: 2;
    border-left: 1px solid var(--rule);
  }

  .home:not(.right) > :global(.column) {
    border-right: 1px solid var(--rule);
  }

  .home.simple {
    grid-template-columns: minmax(0, 1fr);
  }

  .stage {
    min-width: 0;
    overflow: auto;
    padding: calc(var(--page-py) * var(--short)) var(--page-px);
  }

  .card {
    display: flex;
    flex-direction: column;
    max-width: var(--home-max);
    margin-inline: auto;
    overflow: hidden;
    border-radius: var(--radius-card);
    background: var(--card);
    box-shadow:
      0 0 0 1px var(--card-edge),
      0 1px 2px rgba(0, 0, 0, 0.04),
      0 8px 24px -12px rgba(20, 40, 30, 0.18);
  }

  .simple .card {
    max-width: var(--simple-max);
  }

  .drop {
    padding: 14px 14px 10px;
  }

  .drop.compact {
    padding-bottom: 14px;
    border-bottom: 1px solid var(--rule);
  }

  .recent {
    padding: 4px 14px 14px;
  }
</style>
