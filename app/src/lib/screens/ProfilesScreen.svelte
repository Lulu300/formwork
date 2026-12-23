<!-- The Profiles tab (SPEC §14): the profile list, and the profile editor as a view of the
     tab (nav.svelte.ts). While the tab is shown, files dropped on the window go to the
     view on screen. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import LoadFailed from "#lib/ui/LoadFailed.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";

  import { nav } from "#lib/nav.svelte.ts";
  import { drops } from "./profiles/drops.svelte";
  import ProfileList from "./profiles/ProfileList.svelte";

  interface Props {
    /** The tab is shown. */
    active: boolean;
  }

  let { active }: Props = $props();

  const view = $derived(nav.view("profiles"));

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
  <ProfileList />
{/if}
