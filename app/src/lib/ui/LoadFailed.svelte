<!-- The error branch of a lazily loaded dialog of the profile editor: the dialog never
     shows, so a toast says why. -->
<script lang="ts">
  import { onMount } from "svelte";

  import { t } from "$lib/i18n/current.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";

  onMount(() => showToast({ message: t("editor.loadFailed"), tone: "error" }));
</script>
