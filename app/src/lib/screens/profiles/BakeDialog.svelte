<!-- "Bake into the template…" of the Layout tab: the rules of the language shown that
     its Word template can carry, each with its template changes, its warnings, a box and
     whether it leaves the profile, the rules that stay in the profile and why (LAY-09), and
     the styles spell-checked in another language, each with a box left empty and the
     styles that follow it. It starts from the rules as edited plus a pending bake,
     so confirming again keeps the first one; other unsaved changes are not seen, and it
     offers to save them first. With the rules turned off, only the languages are offered.
     When "Bake" is disabled, a line says why. Confirming saves a copy of the current
     template first (on by default) and makes the bake a draft until Save; "Export the
     fixed template…" writes it to a file at once and changes nothing else. -->
<script lang="ts">
  import { save } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";

  import type { BakeOutcome, LayoutKey, LayoutReport } from "#lib/api/layout.ts";
  import type { Warning } from "#lib/api/results.ts";
  import * as resultsApi from "#lib/api/results.ts";
  import * as templatesApi from "#lib/api/templates.ts";
  import { fileName } from "#lib/convert.ts";
  import { t, uiLanguage } from "#lib/i18n/current.svelte.ts";
  import { noteWarnings } from "#lib/profiles.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import { showToast } from "#lib/ui/toasts.svelte.ts";
  import {
    bakePlan,
    bakeRows,
    blockedReason,
    changeLines,
    changesTableStyle,
    REASONS,
    RULE_NAMES,
    unseenChanges,
    warningsOf,
  } from "./bake";
  import { coverReached, styleName, toRows } from "./layout";
  import type { ProfileEditor } from "./profile-editor.svelte";

  interface Props {
    editor: ProfileEditor;
    /** The language whose template the rules go into. */
    lang: string;
    /** What its template already does, for the cover note (LAY-02); `null` when unread. */
    report: LayoutReport | null;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
    onclose: () => void;
  }

  let { editor, lang, report, attempt, onclose }: Props = $props();

  let open = $state(true);
  let outcome = $state<BakeOutcome | null>(null);
  let warnings = $state<Warning[]>([]);
  let failure = $state<string | null>(null);
  /** The rules left out, unticked. */
  let excluded = $state<LayoutKey[]>([]);

  let copyFirst = $state(true);
  let busy = $state(false);

  const language = $derived(uiLanguage());
  /**
   * The rules as the editor shows them, with those of a pending bake and its styles: the
   * window is about them. Read when the window opens and after a save from it.
   */
  const start = () =>
    untrack(() => {
      const { rules, align } = editor.bakeDraft(lang);
      const template = editor.family.variants[lang]?.template ?? "";
      return { draft: rules, pending: align, id: editor.id ?? "", extension: template.endsWith(".dotx") ? "dotx" : "docx" };
    });
  const first = start();
  const { id, extension } = first;
  let started = $state(first);
  const draft = $derived(started.draft);
  /** The styles to align, ticked; those of a pending bake at first. */
  let align = $state<string[]>(first.pending);
  const cover = $derived(coverReached(toRows(draft.layout), report));
  // Turned off, the rules stay as they are and only the languages can be aligned.
  const rulesOn = $derived(draft.layout.enabled !== false);
  const rows = $derived(outcome ? bakeRows(outcome) : []);
  const kept = $derived(outcome?.kept ?? []);
  const plan = $derived(outcome && bakePlan(draft, outcome, excluded, align));
  const languages = $derived(outcome?.languages.length ?? 0);
  const blocked = $derived(
    outcome && blockedReason({ rows, kept: kept.length, languages, excluded, align, rulesOn }),
  );
  // The bake takes the layout as edited; the other unsaved changes it cannot see.
  const unseen = $derived(unseenChanges(editor.changes).length);
  let saving = $state(false);
  let saveError = $state<string | null>(null);

  $effect(() => {
    templatesApi
      .bakeTemplate(id, lang, { ...draft, align: [] }, { dryRun: true })
      .then((dry) => {
        outcome = dry.value;
        warnings = dry.warnings;
      })
      .catch((e) => (failure = resultsApi.commandError(e).message));
  });

  /** Saves the profile, then reads the template again with what was saved. */
  const saveFirst = () =>
    attempt(async () => {
      saveError = null;
      saving = true;
      try {
        const result = await editor.save();
        if (result === null) return;
        if ("message" in result) saveError = result.message;
        else if ("key" in result) saveError = t(result.key, result.params);
        else {
          showToast({ message: t("editor.saved", { name: result.saved.name }) });
          outcome = null;
          excluded = [];
          started = start();
          align = started.pending;
        }
      } finally {
        saving = false;
      }
    });

  /** Ticks or unticks an item of `list`. */
  const toggle = <T,>(list: T[], item: T, on: boolean) =>
    on ? [...list.filter((other) => other !== item), item] : list.filter((other) => other !== item);

  /** A file chosen in the save dialog, named `<id>-<lang>-<suffix>`; `null` when cancelled. */
  const chooseFile = (suffix: string) =>
    save({
      defaultPath: `${id}-${lang}-${suffix}.${extension}`,
      filters: [{ name: t("bake.templateFilter"), extensions: [extension] }],
    });

  const exportFixed = () =>
    attempt(async () => {
      if (!plan) return;
      const out = await chooseFile(t("bake.fixedName"));
      if (!out) return;
      busy = true;
      try {
        const written = await templatesApi.bakeTemplate(id, lang, plan.request, { out });
        noteWarnings(written.warnings);
        showToast({ message: t("bake.exported", { name: fileName(out) }) });
      } finally {
        busy = false;
      }
    });

  const confirm = () =>
    attempt(async () => {
      if (!plan) return;
      if (copyFirst) {
        const out = await chooseFile(t("bake.copyName"));
        if (!out) return;
        await templatesApi.exportTemplate(id, lang, out);
      }
      editor.bake(lang, plan.request, plan.after);
      open = false;
    });
</script>

{#snippet warned(list: Warning[])}
  {#each list as warning, index (index)}
    <p class="warning"><Icon name="warn" size={14} /><span>{warning.message}</span></p>
  {/each}
{/snippet}

<Modal bind:open title={t("bake.title", { lang: lang.toUpperCase() })} width="wide" {onclose}>
  {#if rulesOn}<p>{t("bake.intro")}</p>{/if}
  {#if unseen > 0}
    <div class="unsaved">
      <Icon name="info" size={14} />
      <span>{t("bake.unsaved", { count: unseen })}</span>
      <Button size="small" disabled={saving || busy} onclick={saveFirst}>{t("bake.saveFirst")}</Button>
    </div>
  {/if}
  {#if saveError}<p class="warning"><Icon name="warn" size={14} /><span>{saveError}</span></p>{/if}
  {#if failure}
    <p class="note">{t("bake.failed", { message: failure })}</p>
  {:else if !outcome}
    <p class="note loading"><Spinner label={t("bake.loading")} />{t("bake.loading")}</p>
  {:else}
    {@render warned(warningsOf(warnings, null))}
    {#if !rulesOn}
      <p class="note">{t("bake.rulesOff")}</p>
    {:else}
      <section>
        <h4>{t("bake.rules")}</h4>
        {#if changesTableStyle(rows)}<p class="note">{t("bake.tableStyle")}</p>{/if}
        {#each rows as row (row.rule)}
          <label class="item">
            <input
              type="checkbox"
              checked={!excluded.includes(row.rule)}
              onchange={(event) => (excluded = toggle(excluded, row.rule, !event.currentTarget.checked))}
            />
            <span class="text">
              <span>{t(RULE_NAMES[row.rule])}</span>
              {#each changeLines(row.changes, language, t) as line, index (index)}
                <small>{line}</small>
              {:else}
                <small>{t("bake.already")}</small>
              {/each}
              {#if excluded.includes(row.rule)}
                <small class="outcome kept">{t("bake.unticked")}</small>
              {:else}
                <small class="outcome" class:kept={!row.removed}>
                  {row.removed ? t("bake.leaves") : t("bake.alsoKept")}
                </small>
              {/if}
              {#if row.rule === "page_break_before"}
                {#each cover as paragraph (paragraph)}
                  <small class="cover">
                    {t("layout.cover", { text: paragraph.text, style: styleName(paragraph.style, language) })}
                  </small>
                {/each}
              {/if}
              {@render warned(warningsOf(warnings, row.rule))}
            </span>
          </label>
        {:else}
          <p class="note">{t("bake.nothing")}</p>
        {/each}
      </section>

      {#if kept.length > 0}
        <section>
          <h4>{t("bake.kept")}</h4>
          {#each kept as rule (rule.rule)}
            <div class="item kept">
              <Icon name="info" size={14} />
              <span class="text">
                <span>{t(RULE_NAMES[rule.rule])}</span>
                <small>{t(REASONS[rule.reason])}</small>
                {@render warned(warningsOf(warnings, rule.rule))}
              </span>
            </div>
          {/each}
        </section>
      {/if}
    {/if}

    {#if outcome.languages.length > 0}
      <section>
        <h4>{t("bake.languages")}</h4>
        <p class="note">{t("bake.languagesHint", { lang: outcome.languages[0].to })}</p>
        {#each outcome.languages as style (style.style)}
          <label class="item">
            <input
              type="checkbox"
              checked={align.includes(style.style)}
              onchange={(event) => (align = toggle(align, style.style, event.currentTarget.checked))}
            />
            <span class="text">
              <span>{styleName(style.style, language)}</span>
              <small>{t("bake.languageRow", { lang: style.lang, to: style.to })}</small>
              {#if style.inherited.length > 0}
                <small>{t("bake.also", { names: style.inherited.map((name) => styleName(name, language)).join(", ") })}</small>
              {/if}
              {#if style.kept.length > 0}
                <small>{t("bake.keepLanguage", { names: style.kept.map((name) => styleName(name, language)).join(", ") })}</small>
              {/if}
            </span>
          </label>
        {/each}
      </section>
    {/if}

    <label class="copy">
      <input type="checkbox" bind:checked={copyFirst} />
      <span>{t("bake.copy")}</span>
    </label>
    <p class="note">{t("bake.draft")}</p>
    {#if blocked}
      <p class="blocked" role="status"><Icon name="info" size={14} /><span>{t(blocked)}</span></p>
    {/if}
  {/if}

  {#snippet footer()}
    <span class="spacer">
      <Button disabled={!plan || blocked !== null || busy} onclick={exportFixed}>{t("bake.export")}</Button>
    </span>
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button variant="primary" disabled={!plan || blocked !== null || busy} onclick={confirm}>{t("bake.confirm")}</Button>
  {/snippet}
</Modal>

<style>
  p {
    margin: 0;
  }

  section {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  h4 {
    margin: 4px 0 0;
    color: var(--head);
    font-size: 13px;
    font-weight: 600;
  }

  .item {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 8px 12px;
    border: 1px solid var(--rule-strong);
    border-radius: var(--radius);
    font-size: 13px;
  }

  label.item {
    cursor: pointer;
  }

  .item input {
    margin: 2px 0 0;
  }

  .kept :global(svg) {
    flex: none;
    margin-top: 2px;
    color: var(--muted);
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  small,
  .note {
    color: var(--muted);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .outcome {
    color: var(--head);
  }

  .outcome.kept {
    color: var(--warn);
  }

  .cover {
    color: var(--head);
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

  .unsaved {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 6px 6px 10px;
    border: 1px solid var(--rule);
    border-radius: var(--radius);
    background: var(--fill);
    color: var(--head);
    font-size: 12px;
  }

  .unsaved span {
    flex: 1;
  }

  .unsaved :global(svg),
  .blocked :global(svg) {
    flex: none;
    color: var(--muted);
  }

  .blocked {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    padding: 6px 10px;
    border-radius: var(--radius);
    background: var(--fill);
    color: var(--head);
    font-size: 12px;
  }

  .blocked :global(svg) {
    margin-top: 1px;
  }

  .loading {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .copy {
    display: flex;
    align-items: flex-start;
    gap: 9px;
    font-size: 13px;
    cursor: pointer;
  }

  .copy input {
    margin: 2px 0 0;
  }

  /* The export goes on the left of the footer, apart from Cancel and Bake. */
  .spacer {
    margin-right: auto;
  }
</style>
