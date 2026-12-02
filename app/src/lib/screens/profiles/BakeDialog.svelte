<!-- "Bake into the template…" of the Layout tab (L5): the rules of the language shown that
     its Word template can carry, each with its template changes and a box, the rules that
     stay in the profile and why (LAY-09), and the styles spell-checked in another language,
     each with a box left empty (V4-D4). Confirming saves a copy of the current template
     first (on by default) and makes the bake a draft until Save; "Export the fixed
     template…" writes it to a file at once and changes nothing else. -->
<script lang="ts">
  import { save } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";

  import * as api from "$lib/api";
  import { fileName } from "$lib/convert";
  import { t, uiLanguage } from "$lib/i18n/current.svelte";
  import { noteWarnings } from "$lib/profiles.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";
  import { bakePlan, bakeRows, changeText, REASONS, RULE_NAMES, type Rules } from "./bake";
  import { styleName } from "./layout";
  import type { ProfileEditor } from "./profile-editor.svelte";

  interface Props {
    editor: ProfileEditor;
    /** The language whose template the rules go into. */
    lang: string;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
    onclose: () => void;
  }

  let { editor, lang, attempt, onclose }: Props = $props();

  let open = $state(true);
  let outcome = $state<api.BakeOutcome | null>(null);
  let failure = $state<string | null>(null);
  /** The rules left out, unticked. */
  let excluded = $state<api.LayoutKey[]>([]);
  /** The styles to align, ticked. */
  let align = $state<string[]>([]);
  let copyFirst = $state(true);
  let busy = $state(false);

  const language = $derived(uiLanguage());
  // The rules as the editor shows them when the window opens: the window is about them.
  const { draft, id, extension } = untrack(() => {
    const variant = editor.family.variants[lang];
    const draft: Rules = {
      layout: $state.snapshot(variant?.layout) ?? {},
      pageNumbers: $state.snapshot(variant?.page_numbers) ?? {},
    };
    return { draft, id: editor.id ?? "", extension: variant?.template.endsWith(".dotx") ? "dotx" : "docx" };
  });
  const rows = $derived(outcome ? bakeRows(outcome) : []);
  const kept = $derived(outcome?.kept ?? []);
  const plan = $derived(outcome && bakePlan(draft, outcome, excluded, align));
  const chosen = $derived(rows.some((row) => !excluded.includes(row.rule)) || align.length > 0);

  $effect(() => {
    api
      .bakeTemplate(id, lang, { ...draft, align: [] }, { dryRun: true })
      .then((dry) => {
        outcome = dry.value;
        noteWarnings(dry.warnings);
      })
      .catch((e) => (failure = api.commandError(e).message));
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
        const written = await api.bakeTemplate(id, lang, plan.request, { out });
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
        await api.exportTemplate(id, lang, out);
      }
      editor.bake(lang, plan.request, plan.after);
      open = false;
    });
</script>

<Modal bind:open title={t("bake.title", { lang: lang.toUpperCase() })} width="wide" {onclose}>
  <p>{t("bake.intro")}</p>
  {#if failure}
    <p class="note">{t("bake.failed", { message: failure })}</p>
  {:else if !outcome}
    <p class="note loading"><Spinner label={t("bake.loading")} />{t("bake.loading")}</p>
  {:else}
    <section>
      <h4>{t("bake.rules")}</h4>
      {#each rows as row (row.rule)}
        <label class="item">
          <input
            type="checkbox"
            checked={!excluded.includes(row.rule)}
            onchange={(event) => (excluded = toggle(excluded, row.rule, !event.currentTarget.checked))}
          />
          <span class="text">
            <span>{t(RULE_NAMES[row.rule])}</span>
            {#each row.changes as change, index (index)}
              <small>{changeText(change, language, t)}</small>
            {:else}
              <small>{t("bake.already")}</small>
            {/each}
            <small class="outcome" class:kept={!row.removed}>
              {row.removed ? t("bake.leaves") : t("bake.alsoKept")}
            </small>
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
            </span>
          </div>
        {/each}
      </section>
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
  {/if}

  {#snippet footer()}
    <span class="spacer">
      <Button disabled={!plan || !chosen || busy} onclick={exportFixed}>{t("bake.export")}</Button>
    </span>
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button variant="primary" disabled={!plan || !chosen || busy} onclick={confirm}>{t("bake.confirm")}</Button>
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
