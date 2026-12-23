<!-- The Convert tab (SPEC §14): shows the home page at rest, and loads the profile picker
     and work screen on demand only once a file is opened, keeping the initial startup bundle
     and idle memory small. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import LoadFailed from "#lib/ui/LoadFailed.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import Home from "#lib/screens/home/Home.svelte";
  import { work } from "#lib/work.svelte.ts";

  interface Props {
    /** The screen is the one shown. */
    active: boolean;
  }

  let { active }: Props = $props();
</script>

{#if work.stage === "home"}
  <Home {active} />
{:else}
  {#await import("./ConvertWork.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: ConvertWork }}
    <ConvertWork {active} />
  {:catch}
    <LoadFailed />
  {/await}
{/if}
