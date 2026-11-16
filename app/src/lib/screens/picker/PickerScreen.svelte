<!-- The profile picker as a full view of the overlay slot, with the stage margins of a
     screen, e.g. for the Settings default profile (06-05). -->
<script lang="ts">
  import type { ComponentProps } from "svelte";

  import ProfilePicker from "./ProfilePicker.svelte";

  let props: ComponentProps<typeof ProfilePicker> = $props();
</script>

<div class="screen full">
  <ProfilePicker {...props} />
</div>

<style>
  .full {
    height: 100%;
  }

  .full > :global(.picker) {
    flex: 1;
  }
</style>
