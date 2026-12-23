<!-- The check of a variant's template (TPL-23): after a replace and, while the previous
     template is kept, on each visit of the editor, and whenever the user asks for it from the
     language card's "Check the template" (then without the two choices unless a replaced
     template is pending): the fields that took the place at the
     same position, with Undo while the rows of before are known (TPL-22), each problem
     with its fix (place a field again, change where the body starts, check every style in
     the variant's language), then "Keep the new template" and "Go back to the previous
     template". After a copy from another language, its texts still in that language are
     one more problem, whose button opens "Template texts" (TPL-36). A link opens the help
     on how fields are found in a new template. -->
<script lang="ts">
  import type * as api from "#lib/api/templates.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { languageInText } from "#lib/profiles.svelte.ts";
  import FieldsHelp from "#lib/screens/settings/FieldsHelp.svelte";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import IconButton from "#lib/ui/IconButton.svelte";
  import MatchedList from "./MatchedList.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import { plural } from "./shared";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
  }

  let { editor, attempt }: Props = $props();

  /** The warning of template styles proofed in another language than the variant's (TPL-14). */
  const OTHER_LANGUAGES = "TPL-14.other-languages";

  const pending = $derived(editor.checked);
  const problems = $derived(pending?.check.problems ?? []);
  /** The problems the panel counts: the check's, and the texts a copy left untranslated. */
  const count = $derived(problems.length + (pending?.untranslated ? 1 : 0));
  let busy = $state(false);

  /** The label of the field a fix leads to, else its key. */
  function fieldName(key: string): string {
    const row = (editor.rows[pending?.lang ?? ""] ?? []).find((candidate) => candidate.key === key);
    return row?.label.trim() || key;
  }

  /** Runs `action` once at a time. */
  async function run(action: () => Promise<void>) {
    busy = true;
    try {
      await attempt(action);
    } finally {
      busy = false;
    }
  }
</script>

{#snippet fixButton(fix: api.CheckFix)}
  {#if fix.kind === "field"}
    <Button
      size="small"
      variant="outline"
      aria-label={t("check.fixFieldLabel", { name: fieldName(fix.key) })}
      onclick={() => editor.fix(fix)}
    >
      {t("check.fixField")}
    </Button>
  {:else if fix.kind === "repair_properties"}
    <Button size="small" variant="outline" disabled={busy} onclick={() => run(() => editor.repairProperties())}>
      {t("check.fixProperties")}
    </Button>
  {:else}
    <Button size="small" variant="outline" onclick={() => editor.fix(fix)}>{t("check.fixBodyStart")}</Button>
  {/if}
{/snippet}

<!-- The fix of styles proofed in another language (TPL-14): the variant's one proofing
     language, turned on in the draft as the Layout section's switch does. -->
{#snippet proofingButton(code: string)}
  {#if editor.family.variants[code]?.align_proofing}
    <span class="fixed"><Icon name="check" size={13} />{t("check.fixedProofing")}</span>
  {:else}
    <Button size="small" variant="outline" onclick={() => editor.setAlignProofing(code, true)}>
      {t("check.fixProofing", { language: languageInText(code) })}
    </Button>
  {/if}
{/snippet}

{#if pending}
  {@const lang = pending.lang.toUpperCase()}
  <section class="check" class:problems={count > 0} aria-labelledby="check-title">
    <header>
      <span class="icon"><Icon name={count > 0 ? "warn" : "check"} size={16} /></span>
      <div class="head">
        <h3 id="check-title">{t(pending.check.pending ? "check.title" : "check.titleNow", { lang })}</h3>
        <p>
          {count === 0 ? t("check.clean") : plural(count, "check.problemsOne", "check.problemsOther")}
        </p>
        {#if !pending.check.preview}<p>{t("check.noPreview")}</p>{/if}
        <FieldsHelp links={[{ anchor: "auto", label: t("check.help") }]} />
      </div>
      {#if !pending.check.pending}
        <IconButton icon="close" size="small" label={t("dialog.close")} onclick={() => (editor.checked = null)} />
      {/if}
    </header>
    {#if count > 0}
      <ul class="list">
        {#each problems as problem, index (index)}
          <li>
            <span class="id">{problem.id}</span>
            <span class="message">{problem.message}</span>
            {#if problem.fix}
              {@render fixButton(problem.fix)}
            {:else if problem.key === OTHER_LANGUAGES}
              {@render proofingButton(pending.lang)}
            {/if}
          </li>
        {/each}
        {#if pending.untranslated}
          <li>
            <span class="id">{pending.untranslated.id}</span>
            <span class="message">{pending.untranslated.message}</span>
            <Button size="small" variant="outline" onclick={() => (editor.textsFor = pending.lang)}>{t("check.texts")}</Button>
          </li>
        {/if}
      </ul>
    {/if}
    {#if pending.matched.length > 0}
      <div class="matched">
        {plural(pending.matched.length, "editor.matchedOne", "editor.matchedOther", { lang })}
        <MatchedList {editor} matched={pending.matched} undoable={pending.undoable} />
      </div>
    {/if}
    {#if pending.marked.length > 0}
      <p class="marked">
        {plural(pending.marked.length, "mark.checkOne", "mark.checkOther", { names: pending.marked.join(", ") })}
      </p>
    {/if}
    {#if pending.check.pending}
      <footer>
        <p>{t("check.pendingHint")}</p>
        <span class="buttons">
          <Button disabled={busy} onclick={() => run(() => editor.restoreTemplate())}>{t("check.restore")}</Button>
          <Button variant="primary" disabled={busy} onclick={() => run(() => editor.acceptTemplate())}>
            {t("check.accept")}
          </Button>
        </span>
      </footer>
    {/if}
  </section>
{/if}

<style>
  .check {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    font-size: 13px;
  }

  .check.problems {
    background: var(--warn-soft);
    box-shadow: none;
  }

  header {
    display: flex;
    align-items: flex-start;
    gap: 10px;
  }

  .icon {
    display: grid;
    padding-top: 2px;
    color: var(--jade);
  }

  .problems .icon {
    color: var(--warn);
  }

  .head {
    flex: 1;
    min-width: 0;
  }

  h3 {
    margin: 0;
    font-size: 13.5px;
    font-weight: 600;
  }

  p {
    margin: 2px 0 0;
    overflow-wrap: anywhere;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* The ID, the message that wraps in its own column, and the fix aligned at the right. */
  .list li {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 10px;
  }

  .id {
    color: var(--muted);
    font-family: var(--font-mono);
    font-size: 11.5px;
  }

  .message {
    overflow-wrap: anywhere;
  }

  .fixed {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--jade);
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
  }

  .matched {
    white-space: normal;
  }

  footer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
    padding-top: 10px;
    border-top: 1px solid var(--rule);
  }

  footer p {
    margin: 0;
    color: var(--muted);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    margin-left: auto;
  }
</style>
