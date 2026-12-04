<!-- The note after a variant gets a new template (a replace, or a language added with its
     own): the fields that took the place at the same position, each with Undo (TPL-22),
     then the fields disabled since the template has no place for them (TPL-20), with the
     way to the Fields section. Closing it closes both. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import { targetName } from "$lib/profiles";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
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

{#if summary && summary.matched.length > 0}
  {@const lang = summary.lang.toUpperCase()}
  <Banner>
    {plural(summary.matched.length, "editor.matchedOne", "editor.matchedOther", { lang })}
    <ul class="matched">
      {#each summary.matched as field (field.key)}
        <li>
          <span class="move">
            <strong>{field.label}</strong>
            <span>« {targetName(field.from)} » → « {targetName(field.to)} »</span>
          </span>
          <Button
            size="small"
            variant="outline"
            aria-label={t("editor.matchedUndoLabel", { name: field.label })}
            onclick={() => editor.undoMatch(field.key)}
          >
            {t("editor.matchedUndo")}
          </Button>
        </li>
      {/each}
    </ul>
    {#snippet action()}
      {#if summary.disabled.length === 0}{@render close()}{/if}
    {/snippet}
  </Banner>
{/if}
{#if summary && summary.disabled.length > 0}
  {@const [one, other] =
    summary.action === "added"
      ? (["editor.addedOne", "editor.addedOther"] as const)
      : (["editor.replacedOne", "editor.replacedOther"] as const)}
  <Banner tone="warn">
    {plural(summary.disabled.length, one, other, {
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
  .matched {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 8px 0 0;
    padding: 0;
    list-style: none;
    white-space: normal;
  }

  /* A long target wraps in its own column: every Undo stays at the right, aligned. */
  li {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
  }

  .move {
    display: flex;
    flex-wrap: wrap;
    gap: 0 8px;
    min-width: 0;
  }

  .move strong {
    font-weight: 600;
  }

  .move span {
    color: var(--muted);
    overflow-wrap: anywhere;
  }

  /* The way to the fields the new template disabled, and closing the note. */
  .actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
  }
</style>
