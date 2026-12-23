<!-- The gallery of the 7 built-in themes: the first page of each, its name and,
     with `purposes`, what it is for. The chosen one has a tick. -->
<script lang="ts">
  import type * as api from "#lib/api/themes.ts";
  import { isMessageKey, t, uiLanguage } from "#lib/i18n/current.svelte.ts";
  import { imageUrl } from "#lib/profiles.svelte.ts";
  import Icon from "#lib/ui/Icon.svelte";
  import { picture } from "#lib/ui/picture.svelte.ts";
  import { loadCatalog, loadGallery, themes } from "./theme-catalog.svelte";

  interface Props {
    /** The id of the chosen theme. */
    selected: string;
    onselect: (id: string) => void;
    /** Shows what each theme is for under its name. */
    purposes?: boolean;
    /** Names the group for screen readers. */
    label: string;
  }

  let { selected, onselect, purposes = false, label }: Props = $props();

  $effect(() => {
    loadCatalog(uiLanguage());
    loadGallery(uiLanguage());
  });

  /** What a theme is for, in a few words that fit under its page; the whole purpose is its tooltip. */
  function shortPurpose(theme: api.CatalogTheme): string {
    const key = `gallery.${theme.id}`;
    return isMessageKey(key) ? t(key) : theme.purpose;
  }
</script>

<div class="gallery" class:big={purposes} role="radiogroup" aria-label={label}>
  {#each themes.catalog?.themes ?? [] as theme (theme.id)}
    {@const on = theme.id === selected}
    {@const thumb = themes.thumbs[theme.id]}
    <button
      type="button"
      class="item"
      class:on
      role="radio"
      aria-checked={on}
      title={theme.purpose}
      onclick={() => onselect(theme.id)}
    >
      <span class="paper">
        {#if thumb}
          <img {@attach picture(imageUrl(thumb))} alt="" draggable="false" loading="lazy" decoding="async" />
        {:else}
          <span class="accent" style:background={theme.accent}></span>
        {/if}
        {#if on}<span class="tick"><Icon name="check" size={12} /></span>{/if}
      </span>
      <b>{theme.name}</b>
      {#if purposes}<span class="purpose">{shortPurpose(theme)}</span>{/if}
    </button>
  {:else}
    <p class="loading">{t("appearance.loadingThemes")}</p>
  {/each}
</div>

<style>
  .gallery {
    display: grid;
    grid-template-columns: repeat(7, minmax(0, 1fr));
    gap: 10px;
  }

  .gallery.big {
    gap: 14px 12px;
  }

  .item {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
    cursor: pointer;
  }

  .paper {
    position: relative;
    display: block;
    aspect-ratio: 1.21 / 1;
    overflow: hidden;
    border-radius: 3px;
    background: var(--paper);
    box-shadow:
      0 0 0 1px var(--paper-edge),
      0 4px 12px -6px rgb(0 0 0 / 35%);
  }

  .paper::after {
    content: "";
    position: absolute;
    inset: 0;
    background: var(--paper-dim);
    pointer-events: none;
  }

  .on .paper {
    box-shadow:
      0 0 0 2px var(--jade),
      0 4px 12px -6px rgb(0 0 0 / 35%);
  }

  .item:focus-visible .paper {
    outline: 2px solid var(--jade);
    outline-offset: 3px;
  }

  img {
    display: block;
    width: 100%;
    object-fit: cover;
    object-position: top;
  }

  .accent {
    position: absolute;
    inset: 12% 12% auto;
    height: 10%;
    border-radius: 2px;
    opacity: 0.6;
  }

  .tick {
    position: absolute;
    z-index: 1;
    top: 5px;
    right: 5px;
    display: grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    background: var(--jade);
    color: var(--card);
  }

  b,
  .purpose {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    color: var(--head);
    font-size: 12px;
    font-weight: 600;
  }

  .on b {
    color: var(--title);
  }

  .purpose {
    color: var(--muted);
    font-size: 11px;
  }

  .loading {
    grid-column: 1 / -1;
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  /* Under the wide tier, seven in a row would cut the names. */
  @media (max-width: 1099.98px) {
    .gallery {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
  }
</style>
