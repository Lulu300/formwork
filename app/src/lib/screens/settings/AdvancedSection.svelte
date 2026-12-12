<!-- Settings › Advanced: the PDF engine, the ONLYOFFICE font watch, the profiles, and Formwork itself. -->
<script lang="ts">
  import AboutCard from "./AboutCard.svelte";
  import EngineCard from "./EngineCard.svelte";
  import FontWatchCard from "./FontWatchCard.svelte";
  import ProfilesCard from "./ProfilesCard.svelte";

  interface Props {
    /** The section is shown: what it reads from the computer is read then. */
    active: boolean;
  }

  let { active }: Props = $props();
</script>

<div class="full"><EngineCard {active} /></div>
<div class="full"><FontWatchCard {active} /></div>
<ProfilesCard {active} />
<AboutCard />
