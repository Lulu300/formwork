<!-- The General tab of the editor (05-01, 05-04): identity, output file names, the Word
     template of each language, and deleting the profile. A new profile starts here, from a
     dropped Word template or the blank one (D14). -->
<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";

  import * as api from "$lib/api";
  import { fileName } from "$lib/convert";
  import { fieldLabel, t } from "$lib/i18n/current.svelte";
  import {
    LANGUAGES,
    TEMPLATE_EXTENSIONS,
    languageName,
    patternKeys,
    usedValues,
  } from "$lib/profiles";
  import { languageInText, profileList, reloadProfiles, renderOf } from "$lib/profiles.svelte";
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
  import DeleteDialog from "./DeleteDialog.svelte";
  import { drops, takeDrops } from "./drops.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import LanguageDialog from "./LanguageDialog.svelte";
  import ReplaceDialog from "./ReplaceDialog.svelte";
  import SuggestInput from "./SuggestInput.svelte";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
    /** The profile was deleted. */
    onremoved: () => void;
  }

  let { editor, attempt, onremoved }: Props = $props();

  const family = $derived(editor.family);
  let example = $state<string | null>(null);
  let adding = $state<{ file: string; detected: string } | null>(null);
  let replacing = $state<{ lang: string; file: string; dryRun: api.Output<api.TemplateReport> } | null>(null);
  let deleting = $state(false);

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
      const file = await chooseTemplate();
      if (file) await useTemplate(file);
    });

  const replace = (lang: string) =>
    attempt(async () => {
      const file = await chooseTemplate();
      if (!file) return;
      if (editor.id === null) {
        await editor.chooseTemplate(file);
        return;
      }
      replacing = { lang, file, dryRun: await api.replaceTemplate(editor.id, lang, file, true) };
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
    const path = family.variants[lang]?.template ?? "";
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

<section class="block">
  <h3>{t("editor.outputHeading")} <span class="hint">{t("editor.outputHint")}</span></h3>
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
      {#if example}{t("editor.gives")} <code>{example}.docx</code>{:else}{t("editor.givesInput")}{/if}
    </p>
  </div>
  <Switch checked={clean} onchange={setClean} hint={t("editor.cleanHint")}>{t("editor.clean")}</Switch>
</section>

<section class="block">
  <h3>{t("editor.languagesHeading")} <span class="hint">{t("editor.languagesHint")}</span></h3>
  {#if editor.isNew && editor.languages.length === 0}
    <DropZone dragging={drops.dragging} title={t("editor.dropTitle")} hint={t("editor.dropHint")}>
      <Button variant="primary" onclick={addLanguage}>{t("editor.chooseTemplate")}</Button>
      <Button onclick={() => editor.useBlank()}>{t("editor.blank")}</Button>
    </DropZone>
  {:else}
    <ul class="languages">
      {#each editor.languages as lang (lang)}
        {@const rendering = editor.id !== null && renderOf(editor.id, lang)?.status === "running"}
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
          <span class="file"><Icon name="file" size={15} /><code>{editor.blank ? t("editor.blankTemplate") : templateName(lang)}</code></span>
          {#if rendering}
            <span class="making"><Spinner label={t("preview.making")} />{t("preview.making")}</span>
          {/if}
          <span class="actions">
            {#if !editor.blank}
              <Button size="small" onclick={() => openInWord(lang)}>{t("editor.openInWord")}</Button>
            {/if}
            <Button size="small" onclick={() => replace(lang)}>{t("editor.replace")}</Button>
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

{#if replacing}
  {@const { lang, file, dryRun } = replacing}
  {@const labels = labelsOf(lang)}
  <ReplaceDialog
    {lang}
    {file}
    {dryRun}
    {labels}
    onconfirm={() => attempt(() => editor.replaceTemplate(lang, file, labels))}
    onclose={() => (replacing = null)}
  />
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

  .file {
    display: inline-flex;
    flex: 1;
    align-items: center;
    gap: 6px;
    min-width: 0;
    color: var(--jade);
  }

  .file code {
    overflow: hidden;
    color: var(--head);
    text-overflow: ellipsis;
    white-space: nowrap;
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
  }
</style>
