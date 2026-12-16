<!-- One language of the editor's Général (4.2): its header, its WORD line (the template,
     or one to add) and, with a theme, its THÈME line. Every row of every card sits on the
     same five columns (label, info, two buttons of equal width, "⋯"), set by the list of
     cards, so the buttons and the "⋯" of all the lines line up. -->
<script lang="ts" module>
  /** What the lines of a language card do; each takes the card's language. */
  export interface CardActions {
    openInWord: (lang: string) => void;
    /** Gives the language a new Word template, or its first. */
    replace: (lang: string) => void;
    mark: (lang: string) => void;
    /** Writes the template as marked, or as the user gave it (`original`). */
    exportTemplate: (lang: string, original: boolean) => void;
    bodyStart: (lang: string) => void;
    /** Opens the fixed texts of the language's Word template (4.7). */
    templateTexts: (lang: string) => void;
    /** Gives the language a copy of the Word template of `from` (4.7, TPL-36). */
    copyTemplate: (lang: string, from: string) => void;
    remove: (lang: string) => void;
    /** Opens Apparence on the texts of the language. */
    texts: (lang: string) => void;
    /** Opens the theme words window on the language. */
    words: (lang: string) => void;
    /** Gives the language the default language's texts, after asking when it has texts of its own. */
    copyTexts: (lang: string) => void;
  }
</script>

<script lang="ts">
  import { tick } from "svelte";

  import { commandError } from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import { LANGUAGES, languageName } from "$lib/profiles";
  import { languageInText, renderOf } from "$lib/profiles.svelte";
  import { type Parts, hasTheme, hasWord } from "$lib/parts";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Menu, { type MenuItem } from "$lib/ui/Menu.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";
  import { checkTemplateNow } from "./actions";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import { hasBuiltInWords, loadBuiltInWords } from "./theme-catalog.svelte";
  import { ownTexts, resetTexts, themeLine } from "./theme";

  interface Props {
    editor: ProfileEditor;
    lang: string;
    parts: Parts;
    /** The name the template is shown with. */
    template: string;
    actions: CardActions;
  }

  let { editor, lang, parts, template, actions }: Props = $props();

  const family = $derived(editor.family);
  const installed = $derived(!editor.isNew);
  const rendering = $derived(editor.id !== null && renderOf(editor.id, lang)?.status === "running");
  const language = $derived(languageInText(lang));
  /** The language's name in the UI language, as a title. */
  const title = $derived(language.charAt(0).toLocaleUpperCase() + language.slice(1));

  const languageItems = $derived<MenuItem[]>(
    editor.isNew
      ? [{ label: t("language.removeShort"), onselect: () => editor.removeDraftLanguage(lang), disabled: editor.languages.length === 1 }]
      : [{ label: t("language.removeShort"), onselect: () => actions.remove(lang), disabled: editor.languages.length === 1, tone: "danger" }],
  );
  /** Checks the language's template and brings the check panel into view; a failure shows as a message. */
  async function check() {
    try {
      await checkTemplateNow(editor, lang);
      await tick();
      document.getElementById("check-title")?.scrollIntoView({ block: "nearest" });
    } catch (e) {
      showToast({ tone: "error", message: t("card.checkFailed", { message: commandError(e).message }) });
    }
  }
  /**
   * The template's actions: its check, its texts, a copy of each other language's template, marking
   * and exporting, which need an installed one.
   */
  const wordItems = $derived.by<MenuItem[]>(() => {
    const ready = installed && !editor.blank;
    const copies: MenuItem[] = editor.wordLanguages
      .filter((other) => other !== lang)
      .map((other) => ({
        label: t("card.copyTemplate", { lang: other.toUpperCase() }),
        onselect: () => actions.copyTemplate(lang, other),
        disabled: !ready,
      }));
    const original = !!family.variants[lang]?.original;
    const exports: MenuItem[] = original
      ? [
          { label: t("export.marked"), hint: t("export.markedHint"), onselect: () => actions.exportTemplate(lang, false) },
          { label: t("export.original"), hint: t("export.originalHint"), onselect: () => actions.exportTemplate(lang, true) },
        ]
      : [{ label: t("export.button"), onselect: () => actions.exportTemplate(lang, false), disabled: !ready }];
    return [
      { label: t("card.checkTemplate"), onselect: () => void check(), disabled: !ready },
      { label: t("card.templateTexts"), onselect: () => actions.templateTexts(lang), disabled: !ready },
      ...copies,
      ...(original ? [] : [{ label: t("mark.button"), onselect: () => actions.mark(lang), disabled: !ready }]),
      ...exports,
      { label: t("body.menu"), onselect: () => actions.bodyStart(lang) },
    ];
  });
  const themeItems = $derived<MenuItem[]>([
    { label: t("card.resetTexts"), onselect: () => resetTexts(family, lang), disabled: !ownTexts(family, lang) },
    {
      label: t("card.copyTexts", { lang: family.default_lang.toUpperCase() }),
      onselect: () => actions.copyTexts(lang),
      disabled: lang === family.default_lang,
    },
  ]);

  // Only a profile with a theme has theme words.
  $effect(() => {
    if (family.theme) loadBuiltInWords(lang);
  });
</script>

{#snippet more(items: MenuItem[], label: string)}
  <span class="more">
    <Menu {items} {label} align="right" round>
      {#snippet trigger()}<Icon name="more" size={14} />{/snippet}
    </Menu>
  </span>
{/snippet}

<li class="card">
  <div class="row head">
    <span class="code">{lang.toUpperCase()}</span>
    <span class="info">
      {#if editor.isNew && editor.start === "word"}
        <span class="new-language">
          <Select
            options={LANGUAGES.map((code) => ({ value: code, label: languageName(code) }))}
            value={lang}
            onchange={(code) => editor.setNewLanguage(code)}
          />
        </span>
      {:else}
        <span class="language">{title}</span>
      {/if}
      {#if family.default_lang === lang}
        <span class="default">{t("editor.default")}</span>
      {:else}
        <button type="button" class="link" onclick={() => (family.default_lang = lang)}>{t("editor.makeDefault")}</button>
      {/if}
    </span>
    {@render more(languageItems, t("card.languageMenu", { language }))}
  </div>

  <div class="row">
    <span class="part">{t("parts.word")}</span>
    {#if hasWord(parts)}
      <span class="info">
        <Icon name="file" size={14} /><code title={template}>{template}</code>
        {#if rendering}<Spinner label={t("preview.making")} />{/if}
      </span>
      <Button size="small" disabled={editor.blank} onclick={() => actions.openInWord(lang)}>{t("editor.openInWord")}</Button>
      <Button size="small" onclick={() => actions.replace(lang)}>{t("editor.replace")}</Button>
      {@render more(wordItems, t("card.wordMenu", { language }))}
    {:else}
      <span class="info none">{t("parts.noWord")}</span>
      <span class="both" title={installed ? undefined : t("card.saveFirst")}>
        <Button size="small" disabled={!installed} onclick={() => actions.replace(lang)}>
          <Icon name="plus" size={13} />{t("parts.addWord")}
        </Button>
      </span>
    {/if}
  </div>

  {#if hasTheme(parts)}
    <div class="row">
      <span class="part">{t("parts.theme")}</span>
      <span class="info">{themeLine(family, lang, hasBuiltInWords(lang))}</span>
      <Button size="small" onclick={() => actions.texts(lang)}>{t("card.texts")}</Button>
      <Button size="small" onclick={() => actions.words(lang)}>{t("card.words")}</Button>
      {@render more(themeItems, t("card.themeMenu", { language }))}
    </div>
  {/if}
</li>

<style>
  .card {
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 1px var(--fld-edge);
  }

  .row {
    display: grid;
    grid-template-columns: var(--card-label) minmax(0, 1fr) var(--card-button) var(--card-button) 30px;
    align-items: center;
    column-gap: 8px;
    min-height: 46px;
    padding: 8px 10px 8px 12px;
    font-size: 13px;
  }

  .row + .row {
    border-top: 1px solid var(--rule);
  }

  .row > :global(.button),
  .both :global(.button) {
    width: 100%;
    padding: 0 8px;
  }

  .both {
    grid-column: 3 / 5;
  }

  .more {
    display: flex;
    grid-column: 5;
    justify-content: flex-end;
  }

  .info {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    color: var(--ink);
  }

  .info :global(svg) {
    color: var(--muted);
  }

  .info code {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .info.none {
    color: var(--muted);
  }

  .head .info {
    gap: 10px;
  }

  .code {
    justify-self: start;
    display: inline-grid;
    place-items: center;
    height: 24px;
    padding: 0 8px;
    border-radius: 4px;
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--muted);
    font-family: var(--font-mono);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.03em;
  }

  .language {
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
  }

  .new-language {
    width: 150px;
  }

  .default {
    color: var(--muted);
    font-size: 12px;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--link);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .part {
    color: var(--muted);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }
</style>
