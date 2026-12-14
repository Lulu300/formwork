<!-- A picture of a document page (D11): always white paper, in every theme, a little dimmed
     in the dark ones. It is a static image: nothing in it can be selected. -->
<script lang="ts">
  import { picture } from "./picture.svelte";

  interface Props {
    /** The image, e.g. an asset URL of a preview PNG in the Formwork folder; none yet: blank paper. */
    src?: string;
    alt: string;
  }

  let { src, alt }: Props = $props();
</script>

<figure class="page">
  {#if src}
    <img {@attach picture(src)} {alt} draggable="false" loading="lazy" decoding="async" />
  {/if}
</figure>

<style>
  .page {
    position: relative;
    width: var(--preview-page, 170px);
    max-width: 100%;
    aspect-ratio: 1 / 1.414;
    margin: 0;
    overflow: hidden;
    border-radius: 3px;
    background: var(--paper);
    box-shadow: 0 0 0 1px var(--paper-edge), 0 6px 18px -8px rgba(0, 0, 0, 0.35);
    user-select: none;
  }

  .page::after {
    content: "";
    position: absolute;
    inset: 0;
    background: var(--paper-dim);
    pointer-events: none;
  }

  img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
    pointer-events: none;
  }
</style>
