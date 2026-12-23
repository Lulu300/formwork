<!-- The note after a language is added with its own template: the fields that took the
     place at the same position, each with Undo (TPL-22), the fields marked in the new copy (TPL-28), then the fields disabled since the
     template has no place for them (TPL-20), with the way to the Fields section. Closing it
     closes both. A replaced template has its check instead (ReplaceCheck). -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import Banner from "#lib/ui/Banner.svelte";
  import Button from "#lib/ui/Button.svelte";
  import IconButton from "#lib/ui/IconButton.svelte";
  import MatchedList from "./MatchedList.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import { plural } from "./shared";

  interface Props {
    editor: ProfileEditor;
    /** Offers the way to the Fields section: it is not the one shown. */
    toFields: (() => void) | null;
  }

  let { editor, toFields }: Props = $props();

  const summary = $derived(editor.replaced);
</script>

{#snippet close()}
  <IconButton icon="close" size="small" label={t("dialog.close")} onclick={() => (editor.replaced = null)} />
{/snippet}

{#if summary && (summary.matched.length > 0 || summary.marked.length > 0)}
  {@const lang = summary.lang.toUpperCase()}
  <Banner>
    {#if summary.matched.length > 0}
      {plural(summary.matched.length, "editor.matchedOne", "editor.matchedOther", { lang })}
      <MatchedList {editor} matched={summary.matched} />
    {/if}
    {#if summary.marked.length > 0}
      <span class="marked">
        {plural(summary.marked.length, "mark.checkOne", "mark.checkOther", { names: summary.marked.join(", ") })}
      </span>
    {/if}
    {#snippet action()}
      {#if summary.disabled.length === 0}{@render close()}{/if}
    {/snippet}
  </Banner>
{/if}
{#if summary && summary.disabled.length > 0}
  <Banner tone="warn">
    {plural(summary.disabled.length, "editor.addedOne", "editor.addedOther", {
      lang: summary.lang.toUpperCase(),
      names: summary.disabled.join(", "),
    })}
    {#snippet action()}
      <span class="actions">
        {#if toFields}
          <Button size="small" onclick={toFields}>{t("editor.replacedPlace")}</Button>
        {/if}
        {@render close()}
      </span>
    {/snippet}
  </Banner>
{/if}

<style>
  .marked {
    display: block;
  }

  .marked:not(:first-child) {
    margin-top: 8px;
  }

  /* The way to the fields the new template disabled, and closing the note. */
  .actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
  }
</style>
