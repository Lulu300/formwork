<!-- Shows the questions asked with `confirm`, one at a time. Lives once in the shell. -->
<script lang="ts">
  import Alert from "./Alert.svelte";
  import { alerts, answer } from "./alerts.svelte";
</script>

{#if alerts.current}
  {#key alerts.current}
    <Alert {...alerts.current} onanswer={answer} />
  {/key}
{/if}
