<!-- A profile's template in large (04-02, 03-02): the preview pages of the chosen language,
     with "Export…" and "Edit" when the screen offers them. -->
<script lang="ts">
  import type * as api from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import { profileDetails, profileTitle } from "$lib/profiles";
  import { imageUrl, loadPreview, previewOf, renderOf } from "$lib/profiles.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import PreviewPage from "$lib/ui/PreviewPage.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";

  interface Props {
    profile: api.ProfileFamily;
    /** The language shown first; the default one when absent. */
    initialLang?: string;
    onclose: () => void;
    onedit?: () => void;
    onexport?: () => void;
  }

  let { profile, initialLang, onclose, onedit, onexport }: Props = $props();

  let open = $state(true);
  // svelte-ignore state_referenced_locally
  let lang = $state(initialLang ?? profile.default_lang);

  const languages = $derived(Object.keys(profile.variants));
  const preview = $derived(previewOf(profile.id, lang));

  $effect(() => {
    void loadPreview(profile.id, lang);
  });
</script>

<Modal
  bind:open
  title={profile.name}
  fullTitle={profileTitle(profile)}
  subtitle={profileDetails(profile) || undefined}
  width="large"
  {onclose}
>
  {#snippet actions()}
    {#if languages.length > 1}
      <SegmentedControl
        options={languages.map((code) => ({ value: code, label: code.toUpperCase() }))}
        bind:value={lang}
        label={t("profiles.languages")}
      />
    {/if}
    {#if onexport}
      <Button size="small" onclick={onexport}><Icon name="export" size={14} />{t("profiles.export")}</Button>
    {/if}
    {#if onedit}
      <Button size="small" onclick={onedit}><Icon name="pencil" size={14} />{t("profiles.edit")}</Button>
    {/if}
  {/snippet}
  <div class="pages">
    {#if preview?.files.length}
      {#each preview.files as file, index (file)}
        <PreviewPage src={imageUrl(file)} alt={t("preview.pageAlt", { name: profile.name, page: index + 1 })} />
      {/each}
    {:else if renderOf(profile.id, lang)?.status === "running"}
      <Spinner label={t("preview.making")} size="large" />
    {:else if preview === null}
      <p class="none">{t("preview.none")}</p>
    {/if}
  </div>
</Modal>

<style>
  .pages {
    --preview-page: 220px;
    display: flex;
    gap: 16px;
    min-height: 200px;
    padding: 14px;
    overflow-x: auto;
    border-radius: var(--radius);
    background: var(--fill);
  }

  /* Centred, but scrollable from the first page when the pages overflow (D18). */
  .pages > :global(:first-child) {
    margin-left: auto;
  }

  .pages > :global(:last-child) {
    margin-right: auto;
  }

  .none {
    align-self: center;
    color: var(--muted);
  }

  @container app (max-width: 1099.98px) {
    .pages {
      --preview-page: 150px;
    }
  }
</style>
