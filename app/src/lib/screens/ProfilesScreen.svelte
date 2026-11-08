<!-- The Profiles screen (SPEC §14): a placeholder until the profile management screen lands (WP-28). -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
</script>

<section aria-labelledby="profiles-heading">
  <h2 id="profiles-heading">{t("tabs.profiles")}</h2>
  <p>{t("profiles.placeholder")}</p>
</section>

<style>
  p {
    margin: 0;
    color: var(--muted);
  }
</style>
