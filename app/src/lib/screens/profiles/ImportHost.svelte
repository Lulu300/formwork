<!-- The import window of a profile file, opened from any tab through `importProfiles` or
     `importProfileFile` (profiles.svelte.ts). It sits in the app shell, above the screens. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import LoadFailed from "#lib/ui/LoadFailed.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import { importClosed, importing } from "#lib/profiles.svelte.ts";
</script>

{#if importing.file}
  {#await import("./ImportDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: ImportDialog }}
    {#key importing.file}
      <ImportDialog file={importing.file} onclose={importClosed} />
    {/key}
  {:catch}
    <LoadFailed />
  {/await}
{/if}
