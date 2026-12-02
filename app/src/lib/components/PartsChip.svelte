<!-- What a profile produces as a small chip (V4-D12): `Word`, `Thème` or `Word + Thème`. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import type { Parts } from "$lib/parts";
  import Icon from "$lib/ui/Icon.svelte";

  interface Props {
    parts: Parts;
  }

  let { parts }: Props = $props();
</script>

<span class="chip" class:theme={parts === "theme"} class:both={parts === "word+theme"}>
  {#if parts === "word"}
    <Icon name="file" size={11} />{t("parts.word")}
  {:else if parts === "theme"}
    <Icon name="palette" size={11} />{t("parts.theme")}
  {:else}
    {t("parts.word")}<span class="plus">+</span>{t("parts.theme")}
  {/if}
</span>

<style>
  .chip {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 3px;
    height: 20px;
    padding: 0 7px;
    border-radius: 10px;
    background: var(--card);
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--head);
    font-size: 10.5px;
    font-weight: 600;
    line-height: 1;
    white-space: nowrap;
  }

  .chip.both {
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--jade) 60%, transparent);
  }

  .chip.theme {
    background: var(--pin);
    box-shadow: none;
    color: #fff;
  }

  .plus {
    margin: 0 2px;
    color: var(--jade);
  }
</style>
