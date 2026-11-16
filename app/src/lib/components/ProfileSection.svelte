<!-- Step 2: the profile to convert with, and profile import. -->
<script lang="ts">
  import type { ProfileFamily } from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Card from "$lib/ui/Card.svelte";
  import Select from "$lib/ui/Select.svelte";

  interface Props {
    profiles: ProfileFamily[];
    /** Id of the chosen profile; empty for the profile the document names. */
    selected: string;
    /** The profile the document names, offered as "From the document"; `null` when it names none. */
    fromDocument: string | null;
    /** Profile problems (PRF-01) or the import confirmation. */
    notes: string[];
    onselect: (id: string) => void;
    onimport: () => void;
  }

  let { profiles, selected, fromDocument, notes, onselect, onimport }: Props = $props();

  const options = $derived([
    ...(fromDocument !== null ? [{ value: "", label: t("profile.fromDocument", { id: fromDocument }) }] : []),
    ...profiles.map((profile) => ({ value: profile.id, label: `${profile.name} (${profile.id})` })),
  ]);
</script>

<Card title={t("profile.heading")} step="02">
  <div class="row">
    <label class="sr-only" for="profile">{t("profile.label")}</label>
    <div class="select">
      <Select id="profile" {options} value={selected} onchange={onselect} />
    </div>
    <Button onclick={onimport}>{t("profile.import")}</Button>
  </div>
  {#each notes as note, index (index)}
    <p class="note">{note}</p>
  {/each}
</Card>

<style>
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .select {
    flex: 1;
    min-width: 12rem;
  }

  .note {
    margin: 8px 0 0;
    color: var(--muted);
    font-size: 12.5px;
    overflow-wrap: anywhere;
  }
</style>
