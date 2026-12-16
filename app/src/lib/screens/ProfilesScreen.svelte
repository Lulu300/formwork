<!-- The Profiles tab (SPEC §14): the profile list, and the profile editor as a view of the
     tab (nav.svelte.ts). While the tab is shown, files dropped on the window go to the
     view on screen. The list view also offers "Inspect a Word template": a read-only look
     at a template file, with the way into the creation flow with that file. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import LoadFailed from "$lib/ui/LoadFailed.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";

  import { nav } from "$lib/nav.svelte";
  import { drops } from "./profiles/drops.svelte";
  import { commandError } from "$lib/api";
  import ProfileList from "./profiles/ProfileList.svelte";
  import { pickTemplate, startFrom } from "./profiles/inspect";
  import Banner from "$lib/ui/Banner.svelte";
  import Icon from "$lib/ui/Icon.svelte";

  interface Props {
    /** The tab is shown. */
    active: boolean;
  }

  let { active }: Props = $props();

  const view = $derived(nav.view("profiles"));
  /** The template file being inspected. */
  let inspecting = $state<string | null>(null);
  let error = $state<string | null>(null);

  /** Asks for a template file and opens its inspection. */
  async function inspect() {
    error = null;
    try {
      inspecting = (await pickTemplate()) ?? inspecting;
    } catch (e) {
      error = commandError(e).message;
    }
  }

  /** Leaves the inspection for a new profile that starts from its file. */
  function create(file: string) {
    inspecting = null;
    startFrom(file);
    void nav.push({ name: "profile", id: null }, "profiles");
  }

  $effect(() => {
    if (!active) return;
    const unlisten = getCurrentWebview().onDragDropEvent(({ payload }) => {
      drops.dragging = (payload.type === "enter" || payload.type === "over") && drops.handler !== null;
      if (payload.type === "drop") drops.handler?.(payload.paths);
    });
    return () => {
      drops.dragging = false;
      void unlisten.then((stop) => stop());
    };
  });
</script>

{#if view.name === "profile"}
  {#await import("./profiles/Editor.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: Editor }}
    {#key view}
      <Editor id={view.id} />
    {/key}
  {:catch}
    <LoadFailed />
  {/await}
{:else}
  <div class="tools">
    <span class="hint"><Icon name="info" size={14} />{t("inspect.hint")}</span>
    <Button size="small" onclick={inspect}>{t("inspect.button")}</Button>
  </div>
  {#if error}
    <div class="tools"><Banner tone="error">{error}</Banner></div>
  {/if}
  <ProfileList />
  {#if inspecting}
    {#await import("./profiles/InspectDialog.svelte")}
      <Spinner label={t("editor.loading")} />
    {:then { default: InspectDialog }}
      {#key inspecting}
        <InspectDialog file={inspecting} oncreate={create} onclose={() => (inspecting = null)} />
      {/key}
    {:catch}
      <LoadFailed />
    {/await}
  {/if}
{/if}

<style>
  /* A slim row above the list: the template tools that are not about one profile. */
  .tools {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 12px;
    padding: 10px var(--page-px) 0;
  }

  .tools :global(.banner) {
    flex: 1;
  }

  .hint {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--muted);
    font-size: 12.5px;
  }
</style>
