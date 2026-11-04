<!-- Step 2: the profile to convert with, and profile import. -->
<script lang="ts">
  import type { Profile } from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";

  interface Props {
    profiles: Profile[];
    /** Id of the chosen profile; empty to let the document choose. */
    selected: string;
    /** Offer "From the document" (Word input: the profile embedded in the file). */
    fromDocument: boolean;
    /** Profile problems or the import confirmation. */
    notes: string[];
    onselect: (id: string) => void;
    onimport: () => void;
  }

  let { profiles, selected, fromDocument, notes, onselect, onimport }: Props = $props();
</script>

<section aria-labelledby="profile-heading">
  <h2 id="profile-heading">{t("profile.heading")}</h2>
  <div class="row">
    <label for="profile">{t("profile.label")}</label>
    <select
      id="profile"
      value={selected}
      onchange={(event) => onselect(event.currentTarget.value)}
    >
      {#if fromDocument}
        <option value="">{t("profile.fromDocument")}</option>
      {/if}
      {#each profiles as profile (profile.id)}
        <option value={profile.id}>{profile.name} ({profile.id})</option>
      {/each}
    </select>
    <button type="button" onclick={onimport}>{t("profile.import")}</button>
  </div>
  {#each notes as note, index (index)}
    <p class="note">{note}</p>
  {/each}
</section>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 0.75rem;
  }

  select {
    flex: 1;
    min-width: 12rem;
  }

  .note {
    margin: 0.5rem 0 0;
    color: var(--muted);
    font-size: 0.9rem;
  }
</style>
