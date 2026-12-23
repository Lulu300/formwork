<!-- Adding a language to a profile with a theme: the language, then its Word
     template: a copy of the shown variant's, a template file, or none, when the language
     has the theme only. The fields and typography come from the shown variant. The state of
     the theme words in the language (built in, or English with SMP-19) and a switch to open
     them after the language is added. Its texts follow the default language until translated.
     The language is saved at once. -->
<script lang="ts">
  import { open as openFile } from "@tauri-apps/plugin-dialog";

  import { fileName } from "#lib/convert.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { TEMPLATE_EXTENSIONS } from "#lib/profiles/files.ts";
  import { LANGUAGES, languageName } from "#lib/profiles/list.ts";
  import { languageInText } from "#lib/profiles.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import Select from "#lib/ui/Select.svelte";
  import Switch from "#lib/ui/Switch.svelte";
  import { builtInWords, hasBuiltInWords, loadBuiltInWords } from "./theme-catalog.svelte";
  import type { TemplateChoice } from "./theme";

  interface Props {
    /** The profile name. */
    name: string;
    /** The variant the new one copies. */
    from: string;
    /** The template file name of `from`; `null` when it has the theme only. */
    fromTemplate: string | null;
    /** The languages the profile has. */
    taken: string[];
    /** The profile's default language: the new language's texts follow it. */
    defaultLang: string;
    /** `openWords`: the theme words window opens once the language is added. */
    onadd: (lang: string, template: TemplateChoice, openWords: boolean) => void;
    onclose: () => void;
  }

  let { name, from, fromTemplate, taken, defaultLang, onadd, onclose }: Props = $props();

  let open = $state(true);
  const free = $derived(LANGUAGES.filter((code) => !taken.includes(code)));
  // svelte-ignore state_referenced_locally
  let lang = $state(free[0] ?? "");
  // svelte-ignore state_referenced_locally
  let choice = $state<"copy" | "file" | "none">(fromTemplate ? "copy" : "none");
  let file = $state<string | null>(null);
  const language = $derived(languageInText(lang));
  let openWords = $state(false);
  const builtIn = $derived(hasBuiltInWords(lang));
  /** The built-in word `key` of the language, for the example. */
  const word = (key: string) => builtInWords.get(lang)?.find((row) => row.key === key)?.text ?? "";

  $effect(() => {
    if (lang) loadBuiltInWords(lang);
  });

  async function chooseFile() {
    const chosen = await openFile({
      multiple: false,
      directory: false,
      filters: [{ name: t("template.filter"), extensions: TEMPLATE_EXTENSIONS }],
    });
    if (chosen) {
      file = chosen;
      choice = "file";
    }
  }

  const ready = $derived(lang !== "" && (choice !== "file" || file !== null));

  function add() {
    open = false;
    const template: TemplateChoice =
      choice === "file" && file ? { kind: "file", file } : choice === "copy" ? { kind: "copy" } : { kind: "none" };
    onadd(lang, template, openWords);
  }
</script>

{#snippet option(value: "copy" | "file" | "none", title: string, hint: string, disabled: boolean)}
  <label class="option" class:on={choice === value} class:disabled>
    <input type="radio" name="template-choice" {value} bind:group={choice} {disabled} />
    <span class="texts">
      <b>{title}</b>
      <span>{hint}</span>
    </span>
    {#if value === "file"}
      <Button size="small" onclick={chooseFile}>{t("appearance.choose")}</Button>
    {/if}
  </label>
{/snippet}

<Modal
  bind:open
  title={t("addLanguage.title")}
  subtitle={t("addLanguage.subtitle", { name, lang: from.toUpperCase() })}
  width="wide"
  {onclose}
>
  <label class="caption" for="new-language">{t("addLanguage.language")}</label>
  <Select
    id="new-language"
    options={free.map((code) => ({ value: code, label: languageName(code), hint: code.toUpperCase() }))}
    bind:value={lang}
  />
  <p class="caption">{t("addLanguage.template", { language })}</p>
  <div class="options">
    {@render option(
      "copy",
      t("addLanguage.copy", { lang: from.toUpperCase() }),
      fromTemplate ? t("addLanguage.copyHint", { file: fromTemplate, language }) : t("addLanguage.copyNone"),
      !fromTemplate,
    )}
    {@render option(
      "file",
      t("addLanguage.file"),
      file ? fileName(file) : t("addLanguage.fileHint", { language }),
      false,
    )}
    {@render option("none", t("addLanguage.none"), t("addLanguage.noneHint", { language }), false)}
  </div>
  <p class="note">
    <Icon name={builtIn ? "info" : "warn"} size={14} />
    <span>
      {#if builtIn}
        {t("addLanguage.wordsBuiltIn", {
          language,
          contents: word("contents"),
          page: word("page"),
          of: word("of"),
          default: defaultLang.toUpperCase(),
        })}
      {:else}
        <b>{t("words.noBuiltInTitle", { language })}</b>
        {t("addLanguage.wordsNone", { default: defaultLang.toUpperCase() })}
      {/if}
    </span>
  </p>
  <Switch bind:checked={openWords}>{t("addLanguage.openWords")}</Switch>
  <p class="note">{t("editor.savedAtOnce")}</p>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button variant="primary" disabled={!ready} onclick={add}>{t("addLanguage.add")}</Button>
  {/snippet}
</Modal>

<style>
  .caption {
    margin: 0;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .options {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .option {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 11px 14px;
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 1px var(--fld-edge);
    cursor: pointer;
  }

  .option.on {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1.5px var(--jade);
  }

  .option.disabled {
    opacity: 0.5;
    cursor: default;
  }

  .option input {
    flex: none;
    accent-color: var(--jade);
  }

  .texts {
    display: flex;
    flex: 1;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .texts b {
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
  }

  .texts span {
    overflow: hidden;
    color: var(--muted);
    font-size: 12px;
    text-overflow: ellipsis;
  }

  .note {
    display: flex;
    gap: 6px;
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  .note :global(svg) {
    flex: none;
    margin-top: 1px;
  }
</style>
