<!-- The General tab of the editor (05-01, 05-04, 4.2): one card per language with its WORD
     and THÈME lines (LanguageCard), "Pas de thème · Ajouter un thème…" without a theme,
     then identity, output file names and deleting the profile. A new profile starts here,
     from one start area: a dropped or chosen Word template, the blank one or a
     built-in theme. -->
<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { tick } from "svelte";

  import type { BodyStart } from "#lib/api/profile.ts";
  import type { Output } from "#lib/api/results.ts";
  import type { TemplateReport } from "#lib/api/templates.ts";
  import * as convertApi from "#lib/api/convert.ts";
  import * as profilesApi from "#lib/api/profiles.ts";
  import * as templatesApi from "#lib/api/templates.ts";
  import { fileName } from "#lib/convert.ts";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { fieldLabel, t, uiLanguage } from "#lib/i18n/current.svelte.ts";
  import { type Parts, languageCards } from "#lib/parts.ts";
  import { TEMPLATE_EXTENSIONS, patternKeys } from "#lib/profiles/files.ts";
  import { LANGUAGES, languageName, usedValues } from "#lib/profiles/list.ts";
  import { languageInText, noteWarnings, profileList } from "#lib/profiles.svelte.ts";
  import { confirm } from "#lib/ui/alerts.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import DropZone from "#lib/ui/DropZone.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import Menu from "#lib/ui/Menu.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import Switch from "#lib/ui/Switch.svelte";
  import { showToast } from "#lib/ui/toasts.svelte.ts";
  import FieldsHelp from "#lib/screens/settings/FieldsHelp.svelte";
  import { checkTemplateNow, deleteProfile, exportProfileFile, newMarkdownDocument } from "./actions";
  import { drops, takeDrops } from "./drops.svelte";
  import LanguageCard, { type CardActions } from "./LanguageCard.svelte";
  import LoadFailed from "#lib/ui/LoadFailed.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import SuggestInput from "./SuggestInput.svelte";
  import { copyTexts, ownTexts, type TemplateChoice } from "./theme";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
    /** The profile was deleted. */
    onremoved: () => void;
    /** Opens another section of the editor: a part's own settings, Apparence on the texts of `lang`. */
    onsection: (section: "layout" | "appearance", lang?: string) => void;
  }

  let { editor, attempt, onremoved, onsection }: Props = $props();

  const family = $derived(editor.family);
  let example = $state<string | null>(null);
  let adding = $state<{ file: string; detected: string } | null>(null);
  let replacing = $state<{
    lang: string;
    file: string;
    dryRun: Output<TemplateReport>;
    first: boolean;
  } | null>(null);
  /** A copy of another language's Word template, asked before it is made (TPL-36). */
  let copying = $state<{ lang: string; from: string; dryRun: Output<TemplateReport> } | null>(null);
  /** The language whose fields the window "Marquer les champs" marks. */
  let marking = $state<string | null>(null);
  /** The language whose body start the window sets. */
  let bodyStart = $state<string | null>(null);
  let deleting = $state(false);
  /** The window that adds a language to a profile with a theme is open. */
  let addingLanguage = $state(false);
  /** The theme gallery is open: to add a theme, or to start a new profile from one. */
  let addingTheme = $state(false);

  const cards = $derived(languageCards(family, editor.isNew && editor.start === "word"));
  /** The short line of the Langues heading, by what the profile produces. */
  const LANGUAGES_HINT: Record<Parts, MessageKey> = {
    word: "editor.languagesHint",
    theme: "editor.languagesHintTheme",
    "word+theme": "editor.languagesHintBoth",
  };
  /** The extensions of the files the profile makes, after the output name. */
  const extensions = $derived(
    editor.parts === "word" ? [".docx"] : editor.parts === "theme" ? [".pdf", ".html"] : [".docx", ".pdf", ".html"],
  );

  const organizations = $derived(usedValues(profileList.profiles, "organization"));
  const kinds = $derived(usedValues(profileList.profiles, "kind"));
  const defaultFields = $derived(editor.rows[family.default_lang] ?? []);
  const clean = $derived(
    Object.values(family.variants).every((variant) => variant.options.clean_file_names !== false),
  );

  /** The text shown for a field: its label, else the usual name of its key. */
  const label = (key: string, text: string) => text.trim() || fieldLabel(key);
  /** The label of each field of the variant `lang`, by key, for the note after a new template. */
  const labelsOf = (lang: string) =>
    Object.fromEntries((editor.rows[lang] ?? []).map((row) => [row.key, label(row.key, row.label)]));

  // The live example of the output name, computed by the engine with clean names.
  $effect(() => {
    const pattern = family.output_name ?? "";
    const lang = family.default_lang;
    if (!pattern.trim() || !lang) {
      example = null;
      return;
    }
    const values: Record<string, string> = {};
    for (const key of patternKeys(pattern)) {
      const row = defaultFields.find((candidate) => candidate.key === key);
      values[key] =
        key === "title"
          ? t("editor.sampleTitle")
          : key === "version"
            ? "1.2"
            : key === "date"
              ? new Date().toISOString().slice(0, 10)
              : label(key, row?.label ?? "");
    }
    // The name, language, clean file names and the fields' keys and labels run it again; the
    // rest of the profile is read after the pause, so no other keystroke follows it.
    void clean;
    let stale = false;
    const timer = setTimeout(() => {
      const edited = editor.edited;
      profilesApi
        .outputNamePreview(edited, lang, values)
        .then((name) => !stale && (example = name))
        .catch(() => !stale && (example = null));
    }, 200);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  });

  $effect(() =>
    takeDrops((paths) => {
      const file = paths.find((path) => TEMPLATE_EXTENSIONS.some((ext) => path.toLowerCase().endsWith(`.${ext}`)));
      if (file) void useTemplate(file);
    }),
  );

  /** Asks for a Word template file; `null` when the user cancels. */
  async function chooseTemplate(): Promise<string | null> {
    return open({
      multiple: false,
      directory: false,
      filters: [{ name: t("template.filter"), extensions: TEMPLATE_EXTENSIONS }],
    });
  }

  /** A template for a new profile starts it; for an installed one it adds a language. */
  const useTemplate = (file: string) =>
    attempt(async () => {
      if (editor.isNew) await editor.chooseTemplate(file);
      else adding = { file, detected: await templatesApi.templateLanguage(file) };
    });

  const addLanguage = () =>
    attempt(async () => {
      if (editor.hasTheme) {
        addingLanguage = true;
        return;
      }
      const file = await chooseTemplate();
      if (file) await useTemplate(file);
    });

  /**
   * Adds a language to a profile with a theme, with the Word template chosen in its window,
   * then opens its theme words when asked.
   */
  const addThemedLanguage = (lang: string, template: TemplateChoice, openWords: boolean) =>
    attempt(async () => {
      await (template.kind === "file"
        ? editor.addLanguage(lang, template.file, labelsOf(editor.lang))
        : editor.addLanguage(lang, undefined, {}, template.kind === "none"));
      if (openWords) editor.wordsFor = lang;
    });

  /** Gives a language the default language's theme texts, after asking when it would replace its own. */
  const copyDefaultTexts = (lang: string) =>
    attempt(async () => {
      const from = family.default_lang.toUpperCase();
      const replacing =
        !ownTexts(family, lang) ||
        (await confirm({
          title: t("card.copyTitle", { lang: from }),
          message: t("card.copyText", { lang: from }),
          confirmLabel: t("card.copyConfirm"),
        }));
      if (replacing) copyTexts(family, lang);
    });

  const replace = (lang: string) =>
    attempt(async () => {
      const file = await chooseTemplate();
      if (!file) return;
      if (editor.id === null) {
        await editor.chooseTemplate(file);
        return;
      }
      const dryRun = await templatesApi.replaceTemplate(editor.id, lang, file, true);
      replacing = { lang, file, dryRun, first: !family.variants[lang]?.template };
    });

  /** Asks before giving `lang` a copy of the Word template of `from`, with what the copy finds. */
  const copyTemplate = (lang: string, from: string) =>
    attempt(async () => {
      if (editor.id === null) return;
      const dryRun = await templatesApi.copyTemplate(editor.id, lang, from, true);
      copying = { lang, from, dryRun };
    });

  const removeLanguage = (lang: string) =>
    attempt(async () => {
      const others = editor.languages.filter((code) => code !== lang);
      const fallback = family.default_lang === lang ? others[0] : family.default_lang;
      const removing = await confirm({
        title: t("language.removeTitle", { language: languageInText(lang) }),
        message: `${t("language.removeText", {
          file: templateName(lang),
          language: languageInText(lang),
          fallback: languageInText(fallback ?? ""),
        })}\n\n${t("editor.savedAtOnce")}`,
        confirmLabel: t("language.removeConfirm"),
      });
      if (removing) await editor.removeLanguage(lang);
    });

  /** Opens a language's template in Word: a copy for an installed profile. */
  const openInWord = (lang: string) =>
    attempt(async () => {
      const file = editor.id === null ? editor.template?.file : await templatesApi.templateCopy(editor.id, lang);
      if (file) await convertApi.openPath(file);
    });

  /** Writes a language's template, as marked or as the user gave it, to a file chosen in the save dialog. */
  const exportTemplate = (lang: string, original: boolean) =>
    attempt(async () => {
      if (editor.id === null) return;
      const extension = family.variants[lang]?.template?.split(".").pop() ?? "docx";
      const out = await save({
        defaultPath: `${editor.id}-${lang}${original ? "-original" : ""}.${extension}`,
        filters: [{ name: t("bake.templateFilter"), extensions: [extension] }],
      });
      if (!out) return;
      const written = await templatesApi.exportTemplate(editor.id, lang, out, original);
      noteWarnings(written.warnings);
      showToast({ message: t("export.done", { name: fileName(out) }) });
    });

  const remove = () =>
    attempt(async () => {
      if (editor.id === null) return;
      await deleteProfile(editor.saved);
      onremoved();
    });

  /** Writes a Markdown starter of the installed profile in `lang`. */
  const newDocument = (lang: string) =>
    attempt(async () => {
      if (editor.id !== null) await newMarkdownDocument(editor.id, lang);
    });

  /** The name a language's template is shown with. */
  function templateName(lang: string): string {
    if (editor.blank) return t("editor.blankTemplate");
    if (editor.template) return fileName(editor.template.file);
    const path = family.variants[lang]?.template;
    if (!path) return "";
    const extension = path.slice(path.lastIndexOf(".") + 1) || "docx";
    return `${family.id}-${lang}.${extension}`;
  }

  function setClean(on: boolean) {
    for (const variant of Object.values(family.variants)) {
      if (on) delete variant.options.clean_file_names;
      else variant.options.clean_file_names = false;
    }
  }

  function insertField(key: string) {
    family.output_name = `${family.output_name ?? ""}{${key}}`;
  }

  /** Sets where the body starts in the Word template of `lang`. */
  function setBodyStart(lang: string, start: BodyStart) {
    const variant = family.variants[lang];
    if (variant) variant.body = { start };
  }

  // The fix "change where the body starts" of the check opens the body start of its language.
  $effect(() => {
    if (editor.focus?.kind !== "body_start") return;
    editor.focus = null;
    bodyStart = editor.lang;
  });

  /** Checks the language's template, then brings the check panel into view. */
  const check = (lang: string) =>
    attempt(async () => {
      await checkTemplateNow(editor, lang);
      await tick();
      document.getElementById("check-title")?.scrollIntoView({ block: "nearest" });
    });

  const actions: CardActions = {
    openInWord,
    replace,
    check,
    mark: (lang) => (marking = lang),
    exportTemplate,
    bodyStart: (lang) => (bodyStart = lang),
    templateTexts: (lang) => (editor.textsFor = lang),
    copyTemplate,
    remove: removeLanguage,
    texts: (lang) => onsection("appearance", lang),
    words: (lang) => (editor.wordsFor = lang),
    copyTexts: copyDefaultTexts,
  };
</script>

{#if cards.length === 0}
  <section class="block">
    <DropZone dragging={drops.dragging} title={t("start.title")} hint={t("start.hint")} large>
      <Button variant="primary" onclick={addLanguage}>{t("start.chooseWord")}</Button>
      <Button onclick={() => (addingTheme = true)}>{t("start.chooseTheme")}</Button>
      {#snippet note()}
        {t("start.more")}
        <button type="button" class="link" onclick={() => editor.useBlank()}>{t("editor.blank")}</button>
      {/snippet}
    </DropZone>
  </section>
{:else}
  <section class="block">
    <h3>{t("editor.languagesHeading")} <span class="hint">{t(LANGUAGES_HINT[editor.parts])}</span></h3>
    <ul class="cards">
      {#each cards as card (card.lang)}
        <LanguageCard {editor} lang={card.lang} parts={card.parts} template={templateName(card.lang)} {actions} />
      {/each}
      {#if !editor.hasTheme && !editor.isNew}
        <li class="add-theme">
          <Icon name="palette" size={16} />
          <span><b>{t("parts.noTheme")}.</b> {t("parts.noThemeText")}</span>
          <Button size="small" onclick={() => (addingTheme = true)}><Icon name="plus" size={13} />{t("parts.addTheme")}</Button>
        </li>
      {/if}
    </ul>
    {#if editor.isNew && editor.start === "theme"}
      <div class="language-actions">
        <Menu
          label={t("editor.addLanguage")}
          items={LANGUAGES.filter((code) => !editor.languages.includes(code)).map((code) => ({
            label: languageName(code),
            hint: code.toUpperCase(),
            onselect: () => editor.addDraftLanguage(code),
          }))}
        >
          {#snippet trigger()}<span class="menu-label"><Icon name="plus" size={13} />{t("editor.addLanguage")}</span>{/snippet}
        </Menu>
      </div>
    {:else if editor.isNew}
      <p class="hint">{t("editor.languagesAfterSave")}</p>
    {:else}
      {#if editor.languages.some((lang) => family.variants[lang]?.original)}
        <FieldsHelp lead={t("mark.note")} links={[{ anchor: "auto", label: t("mark.noteLink") }]} />
      {/if}
      <div class="language-actions">
        <Button size="small" onclick={addLanguage}><Icon name="plus" size={13} />{t("editor.addLanguage")}</Button>
        {#if editor.languages.length === 1}
          <Button size="small" onclick={() => newDocument(editor.languages[0])}>
            <Icon name="file" size={13} />{t("starter.new")}
          </Button>
        {:else}
          <Menu
            heading={t("starter.new")}
            items={editor.languages.map((lang) => ({
              label: languageName(lang),
              hint: lang.toUpperCase(),
              onselect: () => newDocument(lang),
            }))}
          >
            {#snippet trigger()}<span class="menu-label"><Icon name="file" size={13} />{t("starter.new")}</span>{/snippet}
          </Menu>
        {/if}
      </div>
    {/if}
  </section>
{/if}

<section class="block">
  <h3>{t("editor.identity")}</h3>
  <div class="grid">
    <div class="field">
      <label for="profile-name">{t("editor.name")}</label>
      <input
        id="profile-name"
        type="text"
        placeholder={t("editor.namePlaceholder")}
        bind:value={family.name}
        oninput={() => editor.nameChanged()}
      />
    </div>
    <div class="field">
      <label for="profile-id">{t("editor.id")}</label>
      <input
        id="profile-id"
        class="mono id"
        type="text"
        readonly={!editor.isNew}
        placeholder={t("editor.idPlaceholder")}
        bind:value={family.id}
        oninput={() => (editor.idTyped = true)}
      />
    </div>
    <div class="field">
      <label for="profile-organization">{t("editor.organization")}</label>
      <SuggestInput
        id="profile-organization"
        bind:value={() => family.organization ?? "", (value) => (family.organization = value)}
        suggestions={organizations}
        placeholder={t("editor.choosePlaceholder")}
      />
    </div>
    <div class="field">
      <label for="profile-kind">{t("editor.kind")}</label>
      <SuggestInput
        id="profile-kind"
        bind:value={() => family.kind ?? "", (value) => (family.kind = value)}
        suggestions={kinds}
        placeholder={t("editor.choosePlaceholder")}
      />
    </div>
  </div>
</section>

<section class="block">
  <h3>
    {t("editor.outputHeading")}
    <span class="hint">{t(editor.parts === "word" ? "editor.outputHint" : "editor.outputHintTheme")}</span>
  </h3>
  <div class="output">
    <div class="pattern">
      <input
        id="output-name"
        class="mono"
        type="text"
        aria-label={t("editor.outputPattern")}
        placeholder={t("editor.outputPlaceholder")}
        bind:value={() => family.output_name ?? "", (value) => (family.output_name = value)}
      />
      <Menu
        heading={t("editor.insertField")}
        items={defaultFields.map((row) => ({
          label: `{${row.key}}`,
          hint: label(row.key, row.label),
          onselect: () => insertField(row.key),
        }))}
        align="right"
      >
        {#snippet trigger()}<span class="add-field"><Icon name="plus" size={13} />{t("editor.field")}</span>{/snippet}
      </Menu>
    </div>
    <p class="example">
      {#if example}{t("editor.gives")} <code>{example}{extensions[0]}</code>{#each extensions.slice(1) as extension (extension)}
          · <code>{extension}</code>{/each}{:else}{t("editor.givesInput")}{/if}
    </p>
  </div>
  <Switch checked={clean} onchange={setClean} hint={t("editor.cleanHint")}>{t("editor.clean")}</Switch>
</section>

{#if !editor.isNew && !editor.builtIn}
  <section class="block danger">
    <div>
      <h3>{t("delete.heading")}</h3>
      <p class="hint">{t("delete.hint")}</p>
    </div>
    <Button variant="destructive" onclick={() => (deleting = true)}>{t("delete.button")}</Button>
  </section>
{/if}

{#if adding}
  {@const file = adding.file}
  {#await import("./LanguageDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: LanguageDialog }}
    <LanguageDialog
      {file}
      detected={adding.detected}
      taken={editor.languages}
      onadd={(lang) => attempt(() => editor.addLanguage(lang, file, labelsOf(editor.lang)))}
      onclose={() => (adding = null)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if addingLanguage}
  {@const from = editor.lang}
  {#await import("./AddLanguageDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: AddLanguageDialog }}
    <AddLanguageDialog
      name={family.name}
      {from}
      fromTemplate={family.variants[from]?.template ? templateName(from) : null}
      taken={editor.languages}
      defaultLang={family.default_lang}
      onadd={addThemedLanguage}
      onclose={() => (addingLanguage = false)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if addingTheme}
  {#await import("./AddThemeDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: AddThemeDialog }}
    <AddThemeDialog
      name={family.name}
      start={editor.isNew}
      onadd={(base) => attempt(() => (editor.isNew ? editor.startFromTheme(base, uiLanguage()) : editor.addTheme(base)))}
      onclose={() => (addingTheme = false)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if replacing}
  {@const { lang, file, dryRun, first } = replacing}
  {@const labels = labelsOf(lang)}
  {#await import("./ReplaceDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: ReplaceDialog }}
    <ReplaceDialog
      {lang}
      {file}
      {dryRun}
      {first}
      {labels}
      onconfirm={() => attempt(() => editor.replaceTemplate(lang, file, labels))}
      onclose={() => (replacing = null)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if copying}
  {@const { lang, from, dryRun } = copying}
  {@const labels = labelsOf(lang)}
  {#await import("./ReplaceDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: ReplaceDialog }}
    <ReplaceDialog
      {lang}
      {from}
      {dryRun}
      {labels}
      onconfirm={() => attempt(() => editor.copyTemplate(lang, from, labels))}
      onclose={() => (copying = null)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if marking !== null && editor.id !== null}
  {#await import("./MarkDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: MarkDialog }}
    <MarkDialog {editor} id={editor.id} lang={marking} {attempt} onclose={() => (marking = null)} />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if deleting}
  {#await import("./DeleteDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: DeleteDialog }}
    <DeleteDialog
      profile={editor.saved}
      ondelete={remove}
      onexport={() => attempt(() => exportProfileFile(editor.saved))}
      onclose={() => (deleting = false)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if bodyStart !== null}
  {@const lang = bodyStart}
  {#await import("./BodyStartDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: BodyStartDialog }}
    <BodyStartDialog
      name={family.name}
      {lang}
      start={family.variants[lang]?.body?.start ?? "marker"}
      onapply={(start) => setBodyStart(lang, start)}
      onclose={() => (bodyStart = null)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

<style>
  .block {
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--rule);
  }

  .block:last-of-type {
    border-bottom: 0;
  }

  h3 {
    margin: 0;
    font-size: 14.5px;
    font-weight: 500;
  }

  .hint {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
    font-weight: 400;
  }

  h3 .hint {
    margin-left: 8px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    gap: 10px 16px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-width: 0;
  }

  label {
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .id[readonly] {
    border-style: dashed;
  }

  /* The example sits under the pattern at every size: a long one never narrows the field. */
  .output {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .pattern {
    position: relative;
    display: flex;
    align-items: center;
  }

  .pattern input {
    padding-right: 86px;
  }

  .pattern :global(.menu-button) {
    position: absolute;
    right: 4px;
  }

  .add-field {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--jade);
    font-size: 12.5px;
  }

  .example {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  .example code {
    color: var(--head);
    overflow-wrap: anywhere;
  }

  /* The language cards share their columns: label, info, two buttons of equal width, "⋯". */
  .cards {
    --card-label: 64px;
    --card-button: 128px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .add-theme {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 11px 10px 11px 14px;
    border: 1px dashed var(--fld-edge);
    border-radius: var(--radius);
    color: var(--muted);
    font-size: 12.5px;
  }

  .add-theme span {
    flex: 1;
  }

  .add-theme b {
    color: var(--head);
    font-weight: 600;
  }

  .language-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .menu-label {
    display: inline-flex;
    align-items: center;
    gap: 4px;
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

  .danger {
    flex-direction: row;
    align-items: center;
    justify-content: space-between;
  }

  @media (max-width: 1099.98px) {
    h3 .hint {
      display: block;
      margin: 2px 0 0;
    }

    .grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }

    .cards {
      --card-label: 50px;
      --card-button: 118px;
    }
  }
</style>
