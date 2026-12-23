<!-- The language variant the Fields, Typography and Layout tabs edit, and "+" to add a
     language by copying the variant shown: its template, fields, typography and layout,
     saved at once. The Layout tab lists only the languages with a Word template. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import { LANGUAGES, languageName } from "#lib/profiles/list.ts";
  import Icon from "#lib/ui/Icon.svelte";
  import Menu from "#lib/ui/Menu.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
    /** The languages offered; all of the profile's by default. */
    languages?: string[];
  }

  let { editor, attempt, languages }: Props = $props();

  const shown = $derived(languages ?? editor.languages);

  const free = $derived(LANGUAGES.filter((lang) => !editor.languages.includes(lang)));
</script>

<div class="switch">
  <span class="caption" id="variant-label">{t("editor.variant")}</span>
  <SegmentedControl
    options={shown.map((lang) => ({ value: lang, label: lang.toUpperCase() }))}
    bind:value={editor.lang}
    labelledby="variant-label"
  />
  {#if !editor.isNew && free.length > 0}
    <Menu
      heading={t("editor.addLanguageFrom", { lang: editor.lang.toUpperCase() })}
      note={t("editor.savedAtOnce")}
      label={t("editor.addLanguage")}
      align="right"
      items={free.map((lang) => ({
        label: languageName(lang),
        hint: lang.toUpperCase(),
        onselect: () => attempt(() => editor.addLanguage(lang)),
      }))}
    >
      {#snippet trigger()}<Icon name="plus" size={14} />{/snippet}
    </Menu>
  {/if}
</div>

<style>
  .switch {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .caption {
    color: var(--muted);
    font-size: 12.5px;
  }
</style>
