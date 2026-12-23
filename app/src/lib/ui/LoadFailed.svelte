<!-- The error branch of a lazily loaded dialog: the dialog never shows, so a toast says
     why. -->
<script lang="ts">
  import { onMount } from "svelte";

  import { t } from "#lib/i18n/current.svelte.ts";
  import { showToast } from "#lib/ui/toasts.svelte.ts";

  onMount(() => showToast({ message: t("ui.loadFailed"), tone: "error" }));
</script>
