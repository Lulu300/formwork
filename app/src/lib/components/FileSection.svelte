<!-- Step 1: the file to convert, dropped on the window or picked with a dialog. -->
<script lang="ts">
  import { fileName } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";

  interface Props {
    /** The chosen file, if any. */
    path: string | null;
    /** A file is being dragged over the window. */
    dragging: boolean;
    /** The file cannot change now (a conversion runs). */
    disabled: boolean;
    /** Opens the file dialog. */
    onchoose: () => void;
  }

  let { path, dragging, disabled, onchoose }: Props = $props();
</script>

<section aria-labelledby="file-heading">
  <h2 id="file-heading">{t("file.heading")}</h2>
  <div class="drop" class:dragging>
    {#if path}
      <p class="name">{fileName(path)}</p>
      <p class="path">{path}</p>
    {:else}
      <p>{t("file.drop")}</p>
    {/if}
    <button type="button" {disabled} onclick={onchoose}>
      {path ? t("file.change") : t("file.choose")}
    </button>
  </div>
</section>

<style>
  .drop {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 0.5rem;
    padding: 1.25rem;
    border: 2px dashed var(--border);
    border-radius: var(--radius);
    text-align: center;
  }

  .dragging {
    border-color: var(--accent);
    background: var(--accent-soft);
  }

  p {
    margin: 0;
  }

  .name {
    font-weight: 600;
  }

  .path {
    color: var(--muted);
    font-size: 0.85rem;
    overflow-wrap: anywhere;
  }
</style>
