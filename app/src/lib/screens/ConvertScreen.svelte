<!-- The Convert tab (SPEC §14): shows the home page at rest, and loads the profile picker
     and work screen on demand only once a file is opened, keeping the initial startup bundle
     and idle memory small. -->
<script lang="ts">
  import Home from "$lib/screens/home/Home.svelte";
  import { work } from "$lib/work.svelte";

  interface Props {
    /** The screen is the one shown. */
    active: boolean;
  }

  let { active }: Props = $props();
</script>

{#if work.stage === "home"}
  <Home {active} />
{:else}
  {#await import("./ConvertWork.svelte") then { default: ConvertWork }}
    <ConvertWork {active} />
  {/await}
{/if}
