<!-- Settings › Advanced: the PDF engine, the profiles, and Formwork itself. -->
<script lang="ts">
  import AboutCard from "./AboutCard.svelte";
  import EngineCard from "./EngineCard.svelte";
  import ProfilesCard from "./ProfilesCard.svelte";

  interface Props {
    /** The section is shown: what it reads from the computer is read then. */
    active: boolean;
  }

  let { active }: Props = $props();
</script>

<div class="full"><EngineCard {active} /></div>
<ProfilesCard {active} />
<AboutCard />
