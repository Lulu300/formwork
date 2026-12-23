<!-- The pages of a preview in the editor's preview column: the page shown, the pager and the
     page thumbnails. -->
<script lang="ts">
  import type * as api from "#lib/api/profiles.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { imageUrl, loadPageThumbs, thumbOf } from "#lib/profiles.svelte.ts";
  import IconButton from "#lib/ui/IconButton.svelte";
  import { picture } from "#lib/ui/picture.svelte.ts";
  import PreviewPage from "#lib/ui/PreviewPage.svelte";

  interface Props {
    preview: api.Preview;
    /** The page asked for, from 0; the last one shows when the preview has fewer. */
    page: number;
    /** Describes the page of this number, from 1. */
    alt: (page: number) => string;
    /** The height in pixels that the window keeps for all but the page. */
    around: number;
    /** The pages are being made again. */
    busy?: boolean;
  }

  let { preview, page = $bindable(), alt, around, busy = false }: Props = $props();

  const files = $derived(preview.files);
  const shown = $derived(Math.min(page, files.length - 1));

  // The pager strip shows small pictures: the pages after the first get theirs now.
  $effect(() => {
    void loadPageThumbs(preview).catch(() => undefined);
  });
</script>

<div class="page" class:busy style:--around="{around}px">
  <PreviewPage src={imageUrl(files[shown])} alt={alt(shown + 1)} />
</div>
<div class="pager">
  <IconButton icon="chevron-left" label={t("preview.previous")} size="small" disabled={shown === 0} onclick={() => (page = shown - 1)} />
  <span>{t("preview.page", { page: shown + 1, pages: preview.pages })}</span>
  <IconButton
    icon="chevron-right"
    label={t("preview.next")}
    size="small"
    disabled={shown >= files.length - 1}
    onclick={() => (page = shown + 1)}
  />
</div>
<div class="thumbs">
  {#each files as file, index (file)}
    <button
      type="button"
      class="thumb"
      aria-current={index === shown ? "true" : undefined}
      aria-label={t("preview.goTo", { page: index + 1 })}
      onclick={() => (page = index)}
    >
      {#if thumbOf(preview, index)}
        <img
          {@attach picture(imageUrl(thumbOf(preview, index) ?? file))}
          alt=""
          draggable="false"
          loading="lazy"
          decoding="async"
        />
      {/if}
    </button>
  {/each}
</div>

<style>
  .page {
    --preview-page: min(100%, calc((100dvh - var(--around)) / 1.414));
    display: flex;
    justify-content: center;
    transition: opacity 0.15s;
  }

  .busy {
    opacity: 0.6;
  }

  .pager {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--muted);
    font-size: 12.5px;
  }

  .thumbs {
    display: flex;
    justify-content: center;
    gap: 6px;
  }

  .thumb {
    position: relative;
    width: 36px;
    aspect-ratio: 1 / 1.414;
    padding: 0;
    overflow: hidden;
    border: 0;
    border-radius: 2px;
    background: var(--paper);
    box-shadow: 0 0 0 1px var(--paper-edge);
    cursor: pointer;
  }

  .thumb::after {
    content: "";
    position: absolute;
    inset: 0;
    background: var(--paper-dim);
    pointer-events: none;
  }

  .thumb[aria-current="true"] {
    box-shadow: 0 0 0 2px var(--jade);
  }

  .thumb img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
  }
</style>
