<!-- The cover of a profile variant: the first preview image on white paper (D11), or a
     blank page while there is none, with a spinner while it is being made. A language
     without a Word template shows the first page of its theme instead (V4-D12). -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import { findProfile, imageUrl, loadPreview, previewOf, renderOf } from "$lib/profiles.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import PreviewPage from "$lib/ui/PreviewPage.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import { loadThemeCover, themeCover } from "./theme-catalog.svelte";

  interface Props {
    id: string;
    lang: string;
    /** The profile name, for screen readers. */
    name: string;
    /** The page to show, from 0. */
    page?: number;
  }

  let { id, lang, name, page = 0 }: Props = $props();

  const profile = $derived(findProfile(id));
  /** The variant has the theme only: its cover is a theme page. */
  const themed = $derived(!!profile?.theme && !profile.variants[lang]?.template);

  $effect(() => {
    if (themed && profile) loadThemeCover(profile, lang);
    else void loadPreview(id, lang);
  });

  const preview = $derived(themed ? undefined : previewOf(id, lang));
  const file = $derived(
    themed && profile ? (themeCover(profile, lang) ?? undefined) : (preview?.thumbs?.[page] ?? preview?.files[page]),
  );
  const rendering = $derived(renderOf(id, lang)?.status === "running");
</script>

<div class="cover">
  {#if file}
    <PreviewPage src={imageUrl(file)} alt={t("preview.pageAlt", { name, page: page + 1 })} />
  {:else}
    <div class="blank" role="img" aria-label={t("preview.none")}>
      {#if rendering}
        <Spinner label={t("preview.making")} />
      {:else if preview === null}
        <Icon name="file" size={22} />
      {/if}
    </div>
  {/if}
</div>

<style>
  .cover {
    --preview-page: 100%;
    width: 100%;
  }

  .blank {
    position: relative;
    display: grid;
    place-items: center;
    width: 100%;
    aspect-ratio: 1 / 1.414;
    overflow: hidden;
    border-radius: 3px;
    background: var(--paper);
    box-shadow: 0 0 0 1px var(--paper-edge);
    color: var(--paper-mut);
  }

  .blank::after {
    content: "";
    position: absolute;
    inset: 0;
    background: var(--paper-dim);
    pointer-events: none;
  }
</style>
