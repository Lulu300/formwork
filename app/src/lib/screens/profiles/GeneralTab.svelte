<!-- The General tab of the editor (05-01, 05-04): identity, output file names, what the
     profile produces (its Word templates and its theme, V4-D12), each language with its
     Word template and theme, and deleting the profile. A new profile starts here, from a
     dropped Word template, the blank one (D14) or a built-in theme. -->
<script lang="ts">
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { tick } from "svelte";

  import * as api from "$lib/api";
  import { fileName } from "$lib/convert";
  import type { MessageKey } from "$lib/i18n";
  import { fieldLabel, t, uiLanguage } from "$lib/i18n/current.svelte";
  import {
    LANGUAGES,
    TEMPLATE_EXTENSIONS,
    languageName,
    patternKeys,
    usedValues,
  } from "$lib/profiles";
  import { languageInText, noteWarnings, profileList, reloadProfiles, renderOf } from "$lib/profiles.svelte";
  import { confirm } from "$lib/ui/alerts.svelte";
  import Button from "$lib/ui/Button.svelte";
  import DropZone from "$lib/ui/DropZone.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import Switch from "$lib/ui/Switch.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";
  import { exportProfileFile, newMarkdownDocument } from "./actions";
  import AddLanguageDialog from "./AddLanguageDialog.svelte";
  import AddThemeDialog from "./AddThemeDialog.svelte";
  import DeleteDialog from "./DeleteDialog.svelte";
  import { drops, takeDrops } from "./drops.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import FieldsHelp from "$lib/screens/settings/FieldsHelp.svelte";
  import LanguageDialog from "./LanguageDialog.svelte";
  import MarkDialog from "./MarkDialog.svelte";
  import ReplaceDialog from "./ReplaceDialog.svelte";
  import SuggestInput from "./SuggestInput.svelte";
  import { DEFAULT_THEME } from "$lib/parts";
  import { baseOf, type TemplateChoice } from "./theme";
  import { themes } from "./theme-catalog.svelte";
  import ThemeGallery from "./ThemeGallery.svelte";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
    /** The profile was deleted. */
    onremoved: () => void;
    /** Opens another section of the editor: a part's own settings. */
    onsection: (section: "layout" | "appearance") => void;
  }

  let { editor, attempt, onremoved, onsection }: Props = $props();

  const family = $derived(editor.family);
  let example = $state<string | null>(null);
  let adding = $state<{ file: string; detected: string } | null>(null);
  let replacing = $state<{
    lang: string;
    file: string;
    dryRun: api.Output<api.TemplateReport>;
    first: boolean;
  } | null>(null);
  /** The language whose fields the window "Marquer les champs" marks. */
  let marking = $state<string | null>(null);
  let deleting = $state(false);
  /** The window that adds a language to a profile with a theme is open. */
  let addingLanguage = $state(false);
  let addingTheme = $state(false);

  const theme = $derived(family.theme);
  const themeName = $derived(baseOf(theme, themes.catalog)?.name ?? "");
  /** The languages without a Word template: the theme cannot be removed while there are some. */
  const themeOnly = $derived(editor.isNew ? [] : editor.languages.filter((lang) => !family.variants[lang]?.template));
  /** The extensions of the files the profile makes, after the output name. */
  const extensions = $derived(
    editor.parts === "word" ? [".docx"] : editor.parts === "theme" ? [".pdf", ".html"] : [".docx", ".pdf", ".html"],
  );
  const upper = (langs: string[]) => langs.map((lang) => lang.toUpperCase()).join(", ");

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

  // The live example of the output name, computed by the engine with clean names (D16).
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
    const edited = editor.edited;
    const timer = setTimeout(() => {
      api
        .outputNamePreview(edited, lang, values)
        .then((name) => (example = name))
        .catch(() => (example = null));
    }, 200);
    return () => clearTimeout(timer);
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
      else adding = { file, detected: await api.templateLanguage(file) };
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

  /** Adds a language to a profile with a theme, with the Word template chosen in its window. */
  const addThemedLanguage = (lang: string, template: TemplateChoice) =>
    attempt(() =>
      template.kind === "file"
        ? editor.addLanguage(lang, template.file, labelsOf(editor.lang))
        : editor.addLanguage(lang, undefined, {}, template.kind === "none"),
    );

  const removeTheme = () =>
    attempt(async () => {
      const removing = await confirm({
        title: t("parts.removeThemeTitle"),
        message: `${t("parts.removeThemeText")}\n\n${t("editor.savedAtOnce")}`,
        confirmLabel: t("parts.removeThemeConfirm"),
      });
      if (removing) await editor.removeTheme();
    });

  const replace = (lang: string) =>
    attempt(async () => {
      const file = await chooseTemplate();
      if (!file) return;
      if (editor.id === null) {
        await editor.chooseTemplate(file);
        return;
      }
      const dryRun = await api.replaceTemplate(editor.id, lang, file, true);
      replacing = { lang, file, dryRun, first: !family.variants[lang]?.template };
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
      const file = editor.id === null ? editor.template?.file : await api.templateCopy(editor.id, lang);
      if (file) await api.openPath(file);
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
      const written = await api.exportTemplate(editor.id, lang, out, original);
      noteWarnings(written.warnings);
      showToast({ message: t("export.done", { name: fileName(out) }) });
    });

  const remove = () =>
    attempt(async () => {
      if (editor.id === null) return;
      await api.removeProfile(editor.id);
      await reloadProfiles();
      showToast({ message: t("delete.done", { name: family.name }) });
      onremoved();
    });

  /** Writes a Markdown starter of the installed profile in `lang`. */
  const newDocument = (lang: string) =>
    attempt(async () => {
      if (editor.id !== null) await newMarkdownDocument(editor.id, lang);
    });

  /** The name a language's template is shown with. */
  function templateName(lang: string): string {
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

  /** The places a body can start at, in the order of the list. */
  const BODY_STARTS: { value: api.BodyStart; label: MessageKey }[] = [
    { value: "marker", label: "body.marker" },
    { value: "after-toc", label: "body.afterToc" },
    { value: "first-heading", label: "body.firstHeading" },
    { value: "replace-all", label: "body.replaceAll" },
  ];

  /** Sets where the body starts in the Word template of `lang`. */
  function setBodyStart(lang: string, start: string) {
    const variant = family.variants[lang];
    if (variant) variant.body = { start: start as api.BodyStart };
  }

  // The fix "change where the body starts" of the check leads to the list of its language.
  $effect(() => {
    if (editor.focus?.kind !== "body_start") return;
    editor.focus = null;
    void tick().then(() => {
      const button = document.getElementById(`body-start-${editor.lang}`);
      button?.scrollIntoView({ block: "center" });
      button?.focus();
    });
  });
</script>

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

{#if !editor.isNew}{@render output()}{/if}

{#snippet output()}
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
{/snippet}

{#snippet partCard(on: boolean, kind: "word" | "theme", title: string, text: string, actions: import("svelte").Snippet)}
  <div class="part" class:on class:add={!on}>
    <span class="part-icon" class:theme={kind === "theme"}><Icon name={kind === "word" ? "file" : "palette"} size={16} /></span>
    <span class="part-text">
      <b>{title}</b>
      <span>{text}</span>
      <span class="part-actions">{@render actions()}</span>
    </span>
  </div>
{/snippet}

{#if editor.isNew}
  <section class="block">
    <h3>{t("start.heading")} <span class="hint">{t("start.hint")}</span></h3>
    <div class="parts" role="radiogroup" aria-label={t("start.heading")}>
      {#each [{ value: "word" as const, title: t("start.word"), text: t("start.wordHint") }, { value: "theme" as const, title: t("start.theme"), text: t("start.themeHint") }] as start (start.value)}
        {@const on = editor.start === start.value}
        <button
          type="button"
          class="part start"
          class:on
          role="radio"
          aria-checked={on}
          onclick={() => attempt(() => editor.startFrom(start.value, DEFAULT_THEME, uiLanguage()))}
        >
          <span class="part-icon" class:theme={start.value === "theme"}>
            <Icon name={start.value === "word" ? "file" : "palette"} size={16} />
          </span>
          <span class="part-text"><b>{start.title}</b><span>{start.text}</span></span>
          <span class="radio" class:on aria-hidden="true"></span>
        </button>
      {/each}
    </div>
  </section>
  {#if editor.start === "theme" && theme}
    <section class="block">
      <h3>{t("start.themeHeading")} <span class="hint">{t("start.themeHeadingHint")}</span></h3>
      <ThemeGallery
        selected={theme.base ?? DEFAULT_THEME}
        onselect={(id) => editor.setBase(id)}
        purposes
        label={t("start.themeHeading")}
      />
    </section>
  {/if}
{:else}
  <section class="block">
    <h3>{t("parts.heading")} <span class="hint">{t("parts.hint")}</span></h3>
    <div class="parts">
      {#snippet wordActions()}
        {#if editor.hasWord}
          <Button size="small" onclick={() => onsection("layout")}>{t("parts.layout")}</Button>
        {:else}
          <Button size="small" onclick={() => replace(family.default_lang)}>
            <Icon name="plus" size={13} />{t("parts.addWord")}
          </Button>
        {/if}
      {/snippet}
      {#snippet themeActions()}
        {#if theme}
          <Button size="small" onclick={() => onsection("appearance")}>{t("parts.appearance")}</Button>
          <span title={themeOnly.length > 0 ? t("parts.removeThemeBlocked", { langs: upper(themeOnly) }) : undefined}>
            <Button size="small" disabled={themeOnly.length > 0} onclick={removeTheme}>{t("parts.removeTheme")}</Button>
          </span>
        {:else}
          <Button size="small" onclick={() => (addingTheme = true)}><Icon name="plus" size={13} />{t("parts.addTheme")}</Button>
        {/if}
      {/snippet}
      {@render partCard(
        editor.hasWord,
        "word",
        editor.hasWord ? t("parts.wordTitle") : t("parts.noWord"),
        editor.hasWord
          ? t("parts.wordText", { langs: upper(editor.wordLanguages) })
          : t("parts.noWordText"),
        wordActions,
      )}
      {@render partCard(
        !!theme,
        "theme",
        theme ? t("parts.themeTitle", { name: themeName }) : t("parts.noTheme"),
        theme ? t("parts.themeText", { langs: upper(editor.languages) }) : t("parts.noThemeText"),
        themeActions,
      )}
    </div>
  </section>
{/if}

{#if !(editor.isNew && editor.start === "theme")}
<section class="block">
  <h3>
    {t(editor.hasTheme ? "editor.languagesHeadingTheme" : "editor.languagesHeading")}
    <span class="hint">{t(editor.hasTheme ? "editor.languagesHintTheme" : "editor.languagesHint")}</span>
  </h3>
  {#if editor.isNew && editor.languages.length === 0}
    <DropZone dragging={drops.dragging} title={t("editor.dropTitle")} hint={t("editor.dropHint")}>
      <Button variant="primary" onclick={addLanguage}>{t("editor.chooseTemplate")}</Button>
      <Button onclick={() => editor.useBlank()}>{t("editor.blank")}</Button>
    </DropZone>
  {:else}
    <ul class="languages">
      {#each editor.languages as lang (lang)}
        {@const rendering = editor.id !== null && renderOf(editor.id, lang)?.status === "running"}
        {@const hasTemplate = editor.isNew || !!family.variants[lang]?.template}
        {@const templateLabel = editor.blank ? t("editor.blankTemplate") : hasTemplate ? templateName(lang) : t("parts.noWord")}
        <li>
          <span class="code">{lang.toUpperCase()}</span>
          {#if editor.isNew}
            <div class="new-language">
              <Select
                options={LANGUAGES.map((code) => ({ value: code, label: languageName(code) }))}
                value={lang}
                onchange={(code) => editor.setNewLanguage(code)}
              />
            </div>
          {:else}
            <span class="language">{languageName(lang)}</span>
          {/if}
          {#if family.default_lang === lang}
            <span class="default">{t("editor.default")}</span>
          {:else}
            <button type="button" class="link" onclick={() => (family.default_lang = lang)}>
              {t("editor.makeDefault")}
            </button>
          {/if}
          <span class="file" class:none={!hasTemplate} title={templateLabel}>
            <Icon name="file" size={15} /><code>{templateLabel}</code>
          </span>
          {#if rendering}
            <span class="making"><Spinner label={t("preview.making")} />{t("preview.making")}</span>
          {/if}
          {#if editor.hasTheme}
            <span class="theme-cell"><Icon name="check" size={13} />{t("parts.theme")}</span>
          {/if}
          <span class="actions">
            {#if !hasTemplate}
              <Button size="small" onclick={() => replace(lang)}>{t("parts.addWord")}</Button>
            {:else}
              {#if !editor.blank}
                <Button size="small" onclick={() => openInWord(lang)}>{t("editor.openInWord")}</Button>
              {/if}
              <Button size="small" onclick={() => replace(lang)}>{t("editor.replace")}</Button>
              {#if !editor.isNew && !editor.blank}
                {#if !family.variants[lang]?.original}
                  <Button size="small" onclick={() => (marking = lang)}>{t("mark.button")}</Button>
                  <Button size="small" onclick={() => exportTemplate(lang, false)}>{t("export.button")}</Button>
                {:else}
                  <Menu
                    heading={t("export.button")}
                    align="right"
                    items={[
                      { label: t("export.marked"), hint: t("export.markedHint"), onselect: () => exportTemplate(lang, false) },
                      { label: t("export.original"), hint: t("export.originalHint"), onselect: () => exportTemplate(lang, true) },
                    ]}
                  >
                    {#snippet trigger()}{t("export.button")}{/snippet}
                  </Menu>
                {/if}
              {/if}
            {/if}
            {#if !editor.isNew}
              <IconButton
                icon="close"
                size="small"
                label={t("language.remove", { language: languageInText(lang) })}
                disabled={editor.languages.length === 1}
                onclick={() => removeLanguage(lang)}
              />
            {/if}
          </span>
        </li>
      {/each}
    </ul>
    {#if editor.isNew}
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
            {#snippet trigger()}<span class="new-document"><Icon name="file" size={13} />{t("starter.new")}</span>{/snippet}
          </Menu>
        {/if}
      </div>
    {/if}
  {/if}
</section>
{:else}
  <section class="block">
    <h3>{t("editor.languagesHeadingTheme")} <span class="hint">{t("start.languagesHint")}</span></h3>
    <div class="chips">
      {#each editor.languages as lang (lang)}
        <span class="chip" class:default={family.default_lang === lang}>
          <button
            type="button"
            class="chip-main"
            title={family.default_lang === lang ? undefined : t("editor.makeDefault")}
            onclick={() => (family.default_lang = lang)}
          >
            {lang.toUpperCase()}{#if family.default_lang === lang}&nbsp;·&nbsp;{t("editor.default")}{/if}
          </button>
          {#if editor.languages.length > 1}
            <button
              type="button"
              class="chip-remove"
              aria-label={t("language.remove", { language: languageInText(lang) })}
              onclick={() => editor.removeDraftLanguage(lang)}
            >
              <Icon name="close" size={11} />
            </button>
          {/if}
        </span>
      {/each}
      <Menu
        label={t("editor.addLanguage")}
        items={LANGUAGES.filter((code) => !editor.languages.includes(code)).map((code) => ({
          label: languageName(code),
          hint: code.toUpperCase(),
          onselect: () => editor.addDraftLanguage(code),
        }))}
      >
        {#snippet trigger()}<span class="add-language"><Icon name="plus" size={13} />{t("editor.addLanguage")}</span>{/snippet}
      </Menu>
    </div>
  </section>
{/if}

{#if !editor.isNew && editor.wordLanguages.length > 0}
  <section class="block">
    <h3>{t("body.heading")} <span class="hint">{t("body.hint")}</span></h3>
    <ul class="body-starts">
      {#each editor.wordLanguages as lang (lang)}
        <li>
          <span class="code" id="body-start-label-{lang}">{lang.toUpperCase()}</span>
          <Select
            id="body-start-{lang}"
            labelledby="body-start-label-{lang}"
            options={BODY_STARTS.map((start) => ({ value: start.value, label: t(start.label) }))}
            value={family.variants[lang]?.body?.start ?? "marker"}
            onchange={(start) => setBodyStart(lang, start)}
          />
        </li>
      {/each}
    </ul>
  </section>
{/if}

{#if editor.isNew}{@render output()}{/if}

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
  <LanguageDialog
    {file}
    detected={adding.detected}
    taken={editor.languages}
    onadd={(lang) => attempt(() => editor.addLanguage(lang, file, labelsOf(editor.lang)))}
    onclose={() => (adding = null)}
  />
{/if}

{#if addingLanguage}
  {@const from = editor.lang}
  <AddLanguageDialog
    name={family.name}
    {from}
    fromTemplate={family.variants[from]?.template ? templateName(from) : null}
    taken={editor.languages}
    onadd={addThemedLanguage}
    onclose={() => (addingLanguage = false)}
  />
{/if}

{#if addingTheme}
  <AddThemeDialog
    name={family.name}
    onadd={(base) => attempt(() => editor.addTheme(base))}
    onclose={() => (addingTheme = false)}
  />
{/if}

{#if replacing}
  {@const { lang, file, dryRun, first } = replacing}
  {@const labels = labelsOf(lang)}
  <ReplaceDialog
    {lang}
    {file}
    {dryRun}
    {first}
    {labels}
    onconfirm={() => attempt(() => editor.replaceTemplate(lang, file, labels))}
    onclose={() => (replacing = null)}
  />
{/if}

{#if marking !== null && editor.id !== null}
  <MarkDialog {editor} id={editor.id} lang={marking} {attempt} onclose={() => (marking = null)} />
{/if}

{#if deleting}
  <DeleteDialog
    profile={editor.saved}
    ondelete={remove}
    onexport={() => attempt(() => exportProfileFile(editor.saved))}
    onclose={() => (deleting = false)}
  />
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
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px 16px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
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

  .body-starts {
    display: grid;
    grid-template-columns: auto minmax(0, 320px);
    justify-content: start;
    align-items: center;
    gap: 8px 12px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .body-starts li {
    display: contents;
  }

  .language-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .new-document {
    display: inline-flex;
    align-items: center;
    gap: 4px;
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

  .languages {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .languages li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    padding: 8px 0;
    border-top: 1px solid var(--rule);
  }

  .code {
    padding: 1px 5px;
    border-radius: 4px;
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--muted);
    font-family: var(--font-mono);
    font-size: 10px;
    font-weight: 600;
  }

  .language {
    min-width: 80px;
    color: var(--head);
  }

  .new-language {
    width: 150px;
  }

  .default {
    color: var(--jade);
    font-size: 12px;
  }

  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--link);
    font-size: 12px;
    cursor: pointer;
  }

  /* Room for a name before the buttons, which go to the next line in a narrow window. */
  .file {
    display: inline-flex;
    flex: 1 1 9rem;
    align-items: center;
    gap: 6px;
    min-width: 9rem;
    color: var(--jade);
  }

  .file code {
    overflow: hidden;
    color: var(--head);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .file.none code {
    color: var(--muted);
    font-family: inherit;
    font-size: 12.5px;
    font-style: italic;
  }

  .theme-cell {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    color: var(--jade);
    font-size: 12px;
    font-weight: 600;
  }

  /* What the profile produces, and what a new one starts from. */
  .parts {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
  }

  .part {
    display: flex;
    align-items: flex-start;
    gap: 11px;
    padding: 12px;
    border: 0;
    border-radius: 10px;
    background: none;
    box-shadow: inset 0 0 0 1px var(--fld-edge);
    color: inherit;
    font: inherit;
    text-align: left;
  }

  .part.on {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1.5px var(--jade);
  }

  .part.add {
    background: repeating-linear-gradient(135deg, transparent 0 8px, var(--fill) 8px 9px);
    box-shadow: inset 0 0 0 1.5px var(--fld-edge);
  }

  .part.start {
    background: none;
    cursor: pointer;
  }

  .part.start.on {
    background: var(--jade-tint);
  }

  .part-icon {
    display: grid;
    flex: none;
    place-items: center;
    width: 32px;
    height: 36px;
    border-radius: 5px;
    background: var(--pin);
    color: #fff;
  }

  .part-icon.theme {
    background: var(--jade);
    color: var(--card);
  }

  .part.add .part-icon {
    opacity: 0.6;
  }

  .part-text {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .part-text b {
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
  }

  .part-text > span {
    color: var(--muted);
    font-size: 12px;
  }

  .part-text > .part-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 7px;
  }

  .part-actions:empty {
    display: none;
  }

  .radio {
    flex: none;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1.5px var(--muted);
  }

  .radio.on {
    box-shadow:
      inset 0 0 0 1.5px var(--jade),
      inset 0 0 0 4px var(--card),
      inset 0 0 0 8px var(--jade);
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    border-radius: 6px;
    box-shadow: inset 0 0 0 1px var(--fld-edge);
    font-family: var(--font-mono);
    font-size: 12px;
    font-weight: 600;
  }

  .chip.default {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1.5px var(--jade);
    color: var(--title);
  }

  .chip-main,
  .chip-remove {
    padding: 5px 8px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .chip-remove {
    padding-left: 0;
    color: var(--muted);
  }

  .add-language {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--head);
    font-size: 12.5px;
  }

  .making {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--muted);
    font-size: 12px;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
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

    .parts {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
