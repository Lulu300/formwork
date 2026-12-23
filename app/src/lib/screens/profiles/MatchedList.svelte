<!-- The fields that took the place at the same position in a new template (TPL-22), each
     with Undo when the rows of before are known: in the note after a new language and in
     the check after a replace. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import { targetName } from "#lib/profiles/targets.ts";
  import Button from "#lib/ui/Button.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import type { MatchedField } from "./replace";

  interface Props {
    editor: ProfileEditor;
    matched: MatchedField[];
    /** Each match can be undone. */
    undoable?: boolean;
  }

  let { editor, matched, undoable = true }: Props = $props();
</script>

<ul class="matched">
  {#each matched as field (field.key)}
    <li>
      <span class="move">
        <strong>{field.label}</strong>
        <span>« {targetName(field.from)} » → « {targetName(field.to)} »</span>
      </span>
      {#if undoable}
        <Button
          size="small"
          variant="outline"
          aria-label={t("editor.matchedUndoLabel", { name: field.label })}
          onclick={() => editor.undoMatch(field.key)}
        >
          {t("editor.matchedUndo")}
        </Button>
      {/if}
    </li>
  {/each}
</ul>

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
</style>
