<!-- The text of a setting in the profile editor: its title, a hint and, for a layout rule,
     what the template does and whether the rule has an effect. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import Badge from "#lib/ui/Badge.svelte";
  import type { Chip } from "./layout";

  interface Props {
    title: string;
    hint?: string;
    /** What the template does. */
    chip?: Chip | null;
    /** The rule has no effect with this template. */
    idle?: boolean;
    id?: string;
  }

  let { title, hint, chip, idle = false, id }: Props = $props();
</script>

<div class="rule-text" {id}>
  <span class="title">{title}</span>
  {#if hint}<span class="hint">{hint}</span>{/if}
  {#if chip || idle}
    <span class="marks">
      {#if chip}<span class="chip" class:on={chip.on} title={chip.text}>{chip.text}</span>{/if}
      {#if idle}<span class="idle" title={t("layout.noEffectHint")}><Badge>{t("layout.noEffect")}</Badge></span>{/if}
    </span>
  {/if}
</div>

<style>
  .rule-text {
    display: flex;
    flex: 1 1 var(--rule-text-width, 16rem);
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .title {
    color: var(--head);
    font-size: 13.5px;
  }

  .hint {
    color: var(--muted);
    font-size: 12px;
  }

  .marks {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
    margin-top: 3px;
  }

  .title + .marks {
    margin-top: 5px;
  }

  /* What the template does: up to two lines, the whole text in the tooltip. */
  .chip {
    display: -webkit-box;
    max-width: 100%;
    padding: 2px 8px;
    overflow: hidden;
    border-radius: 10px;
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--rule);
    color: var(--muted);
    font-size: 11.5px;
    line-height: 1.35;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .chip.on {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--title);
  }

  .idle {
    display: inline-flex;
  }
</style>
