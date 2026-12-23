<!-- Adding a language from a Word template: its language, detected from the template and
     editable, among those the profile does not have yet. The language is saved at once. -->
<script lang="ts">
  import { fileName } from "#lib/convert.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { LANGUAGES, languageName } from "#lib/profiles/list.ts";
  import { languageInText } from "#lib/profiles.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import Select from "#lib/ui/Select.svelte";

  interface Props {
    file: string;
    /** The language detected in the template; `und` when it states none. */
    detected: string;
    /** The languages the profile has. */
    taken: string[];
    onadd: (lang: string) => void;
    onclose: () => void;
  }

  let { file, detected, taken, onadd, onclose }: Props = $props();

  let open = $state(true);
  const free = $derived(LANGUAGES.filter((lang) => !taken.includes(lang)));
  // svelte-ignore state_referenced_locally
  let lang = $state(free.includes(detected) ? detected : (free[0] ?? ""));
</script>

<Modal bind:open title={t("language.title")} subtitle={fileName(file)} {onclose}>
  <label for="template-language">{t("language.label")}</label>
  <Select
    id="template-language"
    options={free.map((code) => ({ value: code, label: languageName(code), hint: code.toUpperCase() }))}
    bind:value={lang}
  />
  <p class="hint">
    {detected === "und" || !free.includes(detected)
      ? t("language.notDetected")
      : t("language.detected", { language: languageInText(detected) })}
  </p>
  <p class="hint">{t("editor.savedAtOnce")}</p>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button
      variant="primary"
      disabled={!lang}
      onclick={() => {
        open = false;
        onadd(lang);
      }}
    >
      {t("language.add")}
    </Button>
  {/snippet}
</Modal>

<style>
  label {
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .hint {
    margin: 0;
    color: var(--muted);
    font-size: 12.5px;
  }
</style>
