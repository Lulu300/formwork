<!-- What a profile produces, as a small chip (V4-D12): `Word`, `Thème` or `Word + Thème`.
     On a cover it floats over the page's top left corner. -->
<script lang="ts">
  import type * as api from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import Icon from "$lib/ui/Icon.svelte";

  interface Props {
    parts: api.Parts;
    /** Floats over a cover. */
    onCover?: boolean;
  }

  let { parts, onCover = false }: Props = $props();
</script>

<span class="part" class:on-cover={onCover} class:word={parts === "word"} class:theme={parts === "theme"} class:both={parts === "word+theme"}>
  {#if parts === "word"}
    <Icon name="file" size={11} />{t("parts.word")}
  {:else if parts === "theme"}
    <Icon name="palette" size={11} />{t("parts.theme")}
  {:else}
    {t("parts.word")} <b>+</b> {t("parts.theme")}
  {/if}
</span>

<style>
  .part {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 19px;
    padding: 0 7px 0 5px;
    border-radius: 10px;
    font-size: 10.5px;
    font-weight: 600;
    line-height: 1;
    white-space: nowrap;
  }

  .word {
    background: var(--card);
    box-shadow: 0 0 0 1px var(--line-in);
    color: var(--title);
  }

  .theme {
    background: var(--title);
    color: var(--card);
  }

  .both {
    padding: 0 7px;
    background: var(--card);
    box-shadow: 0 0 0 1px var(--jade);
    color: var(--title);
  }

  b {
    color: var(--jade);
    font-weight: 600;
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .theme {
    background: var(--jade);
    color: var(--bg);
  }

  .on-cover {
    position: absolute;
    top: 6px;
    left: 6px;
    z-index: 1;
    box-shadow:
      0 0 0 1px var(--line-in),
      0 2px 6px rgb(0 0 0 / 18%);
  }

  .on-cover.theme {
    box-shadow: 0 2px 6px rgb(0 0 0 / 25%);
  }
</style>
