<!-- The import window of a profile file, opened from any tab through `importProfiles` or
     `importProfileFile` (profiles.svelte.ts). It sits in the app shell, above the screens. -->
<script lang="ts">
  import { importClosed, importing } from "$lib/profiles.svelte";
  import ImportDialog from "./ImportDialog.svelte";
</script>

{#if importing.file}
  {#key importing.file}
    <ImportDialog file={importing.file} onclose={importClosed} />
  {/key}
{/if}
