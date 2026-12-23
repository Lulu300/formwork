<!-- The window at the first start after an update (SPEC §14, Updates): the version now
     running, what is new since the version that ran before, in the interface language, and
     "Full changelog", which opens the release page. It opens once the what's-new text is
     read, so it never grows while shown. -->
<script lang="ts">
  import * as api from "#lib/api/app.ts";
  import { t, uiLanguage } from "#lib/i18n/current.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import { type Release, loadReleases, releasesSince } from "#lib/whats-new/index.ts";

  interface Props {
    note: api.UpdateNote;
    onclose: () => void;
  }

  let { note, onclose }: Props = $props();

  let open = $state(true);
  let releases = $state<Release[] | null>(null);

  $effect(() => {
    const { version, previous } = note;
    void loadReleases(uiLanguage()).then((all) => (releases = releasesSince(all, previous, version)));
  });

  function openChangelog() {
    void api.openReleasePage(note.version).catch(() => undefined);
  }
</script>

{#if releases}
  <Modal bind:open title={t("updated.title", { version: note.version })} {onclose}>
    {#if releases.length === 0}
      <p>{t("updated.noDetails")}</p>
    {/if}
    {#each releases as release (release.version)}
      <section>
        {#if releases.length > 1}<h3>{release.version}</h3>{/if}
        <ul>
          {#each release.lines as line, index (index)}<li>{line}</li>{/each}
        </ul>
      </section>
    {/each}
    {#snippet footer()}
      <Button onclick={openChangelog}>{t("updated.changelog")}</Button>
      <Button variant="primary" onclick={() => (open = false)}>{t("updated.ok")}</Button>
    {/snippet}
  </Modal>
{/if}

<style>
  p {
    margin: 0;
    font-size: 13px;
  }

  h3 {
    margin: 0 0 4px;
    color: var(--muted);
    font-size: 12px;
    font-weight: 600;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding-left: 18px;
    font-size: 13px;
    line-height: 1.45;
  }

  li::marker {
    color: var(--jade);
  }
</style>
