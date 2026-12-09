<!-- "Textes du modèle" (4.7, SPEC §14, §10): the fixed texts of one language's Word
     template, opened from its card or the check after a copy. A search and "Changed only",
     then the texts in groups by part, one row per line: the original on the left, muted
     and named by its language when the template was copied ("Original (FR)"), the text on
     the right with its tokens as chips that cannot be removed or moved (TPL-32), a button
     back to the original when it has the same tokens, and what else the line renames
     (TPL-35). "Apply" saves the template at once, like Replace, then shows the warnings
     under their rows (TPL-31, TPL-33, TPL-34); the previews go out of date. -->
<script lang="ts">
  import { onMount } from "svelte";

  import * as api from "$lib/api";
  import { fieldLabel, t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import SearchField from "$lib/ui/SearchField.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import Switch from "$lib/ui/Switch.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import { plural } from "./shared";
  import {
    canRevert,
    copiedFrom,
    editsOf,
    joined,
    lineNamed,
    lostTokens,
    plainText,
    type Rename,
    renames,
    segments,
    textGroups,
    tokenName,
    warningsByText,
  } from "./template-texts";
  import TextLine from "./TextLine.svelte";

  interface Props {
    editor: ProfileEditor;
    /** The installed profile. */
    id: string;
    lang: string;
    onclose: () => void;
  }

  let { editor, id, lang, onclose }: Props = $props();

  let open = $state(true);
  let texts = $state<api.TemplateText[] | null>(null);
  let failure = $state<string | null>(null);
  /** The language the original is in, when the template was copied from another one. */
  let source = $state<string | null>(null);
  /** The new texts typed, by id, until applied. */
  let drafts = $state<Record<string, string>>({});
  let query = $state("");
  let changedOnly = $state(false);
  let busy = $state(false);
  /** The warnings of the last apply, by the id of the line they name; `""` for the others. */
  let warned = $state<Record<string, api.Warning[]>>({});
  /** Why the last apply failed, by the id of the line it names; `""` when it names none. */
  let refused = $state<Record<string, string>>({});

  const variant = $derived(editor.family.variants[lang]);
  /** The label of each field, by key: a field token shows it. */
  const labels = $derived(
    Object.fromEntries((editor.rows[lang] ?? []).map((row) => [row.key, row.label.trim() || fieldLabel(row.key)])),
  );
  const edits = $derived(texts ? editsOf(texts, drafts) : []);
  const now = (text: api.TemplateText) => drafts[text.id] ?? text.text;
  /** A line that differs from its original: it has a button back to it. */
  const differs = (text: api.TemplateText) => text.original !== null && now(text) !== text.original;

  onMount(() => void load());

  /** Reads the texts and, unless this session made the copy, which language their original is in. */
  async function load() {
    try {
      const own = await api.templateTexts(id, lang);
      texts = own;
      source = editor.copiedFrom[lang] ?? null;
      if (source !== null) return;
      const others = editor.wordLanguages.filter((other) => other !== lang);
      const lists = await Promise.all(others.map((other) => api.templateTexts(id, other).catch(() => [])));
      source = copiedFrom(lang, own, Object.fromEntries(others.map((other, at) => [other, lists[at]])), editor.family.default_lang);
    } catch (e) {
      failure = api.commandError(e).message;
    }
  }

  /** The lines the search and "Changed only" keep, in their groups. */
  const groups = $derived.by(() => {
    if (!texts) return [];
    const search = query.trim().toLocaleLowerCase();
    const kept = texts.filter(
      (text) =>
        (!changedOnly || differs(text)) &&
        (!search || [now(text), text.original ?? ""].some((line) => plainText(line).toLocaleLowerCase().includes(search))),
    );
    return textGroups(kept, t);
  });

  const name = (token: string) => tokenName(token, labels, t);

  /** What else editing the line renames, as it reads under the row. */
  function renameText(rename: Rename): string {
    if (rename.kind === "column") return t("texts.renamesColumn");
    const field = labels[rename.field] ?? rename.field;
    return t(rename.kind === "group" ? "texts.renamesGroup" : "texts.renamesOption", { name: field });
  }

  /** The new text of a line; equal to the template's, it is no edit. */
  function edit(text: api.TemplateText, value: string) {
    const { [text.id]: _old, ...others } = drafts;
    drafts = value === text.text ? others : { ...others, [text.id]: value };
    const { [text.id]: _refused, ...rest } = refused;
    refused = rest;
  }

  /** Saves the edits once every line keeps its tokens (TPL-32), then shows the warnings by line. */
  async function apply() {
    if (!texts || edits.length === 0) return;
    const lost = Object.fromEntries(
      edits.flatMap((change) => {
        const tokens = lostTokens(texts?.find((text) => text.id === change.id)?.text ?? "", change.text);
        return tokens ? [[change.id, t("texts.tokensKept", { tokens: tokens.join(", ") })]] : [];
      }),
    );
    refused = lost;
    if (Object.keys(lost).length > 0) return;
    busy = true;
    try {
      const done = await editor.editTemplateTexts(lang, edits);
      if (!done) return;
      const ids = done.value.texts.map((text) => text.id);
      texts = done.value.texts;
      drafts = {};
      warned = warningsByText(done.warnings, ids);
      const count = done.value.changed.length;
      showToast({ message: plural(count, "texts.appliedOne", "texts.appliedOther", { lang: lang.toUpperCase() }) });
    } catch (e) {
      const message = api.commandError(e).message;
      refused = { [lineNamed(message, texts.map((text) => text.id))]: message };
    } finally {
      busy = false;
    }
  }
</script>

{#snippet notes(list: api.Warning[])}
  {#each list as warning, index (index)}
    <p class="warning"><Icon name="warn" size={14} /><span><b>{warning.id}</b> {warning.message}</span></p>
  {/each}
{/snippet}

<Modal bind:open title={t("texts.title", { lang: lang.toUpperCase() })} subtitle={editor.family.name} width="large" {onclose}>
  <p class="hint">{t("texts.intro")}</p>
  {#if failure}
    <p class="hint">{t("texts.failed", { message: failure })}</p>
  {:else if !texts}
    <p class="hint loading"><Spinner label={t("texts.loading")} />{t("texts.loading")}</p>
  {:else if texts.length === 0}
    <p class="hint">{t("texts.empty")}</p>
  {:else}
    <div class="toolbar">
      <div class="search"><SearchField bind:value={query} label={t("texts.search")} /></div>
      <Switch bind:checked={changedOnly}>{t("texts.changedOnly")}</Switch>
    </div>
    {@render notes(warned[""] ?? [])}
    {#if refused[""]}<p class="warning"><Icon name="warn" size={14} /><span>{refused[""]}</span></p>{/if}

    <div class="list">
      <div class="columns" aria-hidden="true">
        <span>{source ? t("texts.originalOf", { lang: source.toUpperCase() }) : t("texts.original")}</span>
        <span>{t("texts.current")}</span>
      </div>
      {#each groups as group (group.key)}
        <h3 class="caption">{group.title}</h3>
        {#each group.texts as text, index (text.id)}
          {@const current = now(text)}
          {@const parts = segments(current) ?? [{ kind: "text" as const, text: current }]}
          {@const label = t("texts.lineLabel", { part: group.title, n: index + 1 })}
          <div class="row">
            {#if text.original === null}
              <p class="missing">{t("texts.noOriginal")}</p>
            {:else}
              <TextLine parts={segments(text.original) ?? []} {name} label={t("texts.original")} readonly />
            {/if}
            <TextLine
              {parts}
              {name}
              {label}
              changed={drafts[text.id] !== undefined}
              invalid={refused[text.id] !== undefined}
              onchange={(next) => edit(text, joined(next))}
            />
            {#if differs(text) && canRevert(text)}
              <IconButton icon="refresh" size="small" label={t("texts.reset")} onclick={() => edit(text, text.original ?? "")} />
            {/if}
            {#each renames(text, variant ?? { fields: {}, options: {} }) as rename (rename.kind)}
              <p class="note"><Icon name="info" size={13} /><span>{renameText(rename)}</span></p>
            {/each}
            {#if refused[text.id]}
              <p class="warning"><Icon name="warn" size={14} /><span>{refused[text.id]}</span></p>
            {/if}
            {#if warned[text.id]}<div class="notes">{@render notes(warned[text.id])}</div>{/if}
          </div>
        {/each}
      {:else}
        <p class="hint">{t("texts.none")}</p>
      {/each}
    </div>
  {/if}

  {#snippet footer()}
    <span class="status">{edits.length > 0 ? plural(edits.length, "texts.changedOne", "texts.changedOther") : ""}</span>
    <Button onclick={() => (open = false)}>{t(edits.length > 0 ? "dialog.cancel" : "dialog.close")}</Button>
    <Button variant="primary" disabled={edits.length === 0 || busy} onclick={apply}>{t("texts.apply")}</Button>
  {/snippet}
</Modal>

<style>
  p {
    margin: 0;
  }

  .hint {
    color: var(--muted);
    font-size: 12.5px;
  }

  .loading {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .search {
    width: 280px;
  }

  /* The list scrolls under the search; the window keeps its height. Each row: the
     original, the text, and the button back to the original. */
  .list {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.25fr) 30px;
    column-gap: 12px;
    max-height: min(460px, 52vh);
    overflow: auto;
  }

  .columns,
  .row {
    display: grid;
    grid-column: 1 / -1;
    grid-template-columns: subgrid;
    align-items: center;
  }

  .columns {
    padding-bottom: 2px;
    color: var(--muted);
    font-size: 12px;
  }

  .caption {
    grid-column: 1 / -1;
    margin: 0;
    padding: 14px 0 6px;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .row {
    row-gap: 4px;
    padding: 5px 0;
    border-bottom: 1px solid var(--rule);
  }

  /* What follows a row takes the text column. */
  .row > .note,
  .row > .warning,
  .row > .notes {
    grid-column: 2 / 3;
  }

  .notes {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .missing {
    color: var(--muted);
    font-size: 12.5px;
    font-style: italic;
  }

  .note {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--muted);
    font-size: 12px;
  }

  .note :global(svg) {
    flex: none;
  }

  .warning {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 5px 9px;
    border-radius: var(--radius);
    background: var(--warn-soft);
    color: var(--head);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .warning :global(svg) {
    flex: none;
    margin-top: 1px;
    color: var(--warn);
  }

  .status {
    margin-right: auto;
    color: var(--muted);
    font-size: 12.5px;
  }
</style>
