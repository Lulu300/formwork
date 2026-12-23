<!-- The template preview column of the editor: the language pills of the languages with a
     Word template, the page shown, the page thumbnails and "Open in Word". A language whose
     preview is being made has a dot. A preview, once made, is saved at once in the profile;
     pages made before a change in the profile say so and offer an update, and say why when
     the last save marked the template again (TPL-29). A profile with a
     theme too puts the Word / Theme switch in the heading. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import * as convertApi from "#lib/api/convert.ts";
  import * as templatesApi from "#lib/api/templates.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { loadPreview, previewOf, renderInBackground, renderOf, retryRender } from "#lib/profiles.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import LangPills from "#lib/ui/LangPills.svelte";
  import { previewState } from "./preview-state";
  import PreviewColumn from "./PreviewColumn.svelte";
  import PreviewMessage from "./PreviewMessage.svelte";
  import PreviewPages from "./PreviewPages.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
    /** The Word / Theme switch, beside the heading. */
    switcher?: Snippet;
  }

  let { editor, attempt, switcher }: Props = $props();

  let page = $state(0);

  const id = $derived(editor.id);
  const languages = $derived(editor.wordLanguages);
  /** The language shown: the editor's, else the first with a Word template. */
  const lang = $derived(languages.includes(editor.lang) ? editor.lang : (languages[0] ?? ""));
  const preview = $derived(id === null ? null : previewOf(id, lang));
  const render = $derived(id === null ? undefined : renderOf(id, lang));
  const shown = $derived(previewState(preview, render));
  const marked = $derived(
    id === null ? [] : languages.filter((code) => renderOf(id, code)?.status === "running"),
  );

  $effect(() => {
    if (id !== null && lang) void loadPreview(id, lang);
  });

  $effect(() => {
    void lang;
    page = 0;
  });

  /** Opens the template of the shown language in Word: a copy for an installed profile. */
  const openInWord = () =>
    attempt(async () => {
      const file = id === null ? editor.template?.file : await templatesApi.templateCopy(id, lang);
      if (file) await convertApi.openPath(file);
    });
</script>

<PreviewColumn
  label={t("preview.heading")}
  title={t(switcher || languages.length === 0 ? "preview.short" : "preview.heading")}
  {switcher}
>
  {#if languages.length > 0}
    <div class="langs">
      <LangPills
        {languages}
        selected={lang}
        onselect={(code) => (editor.lang = code)}
        {marked}
        label={t("profiles.languages")}
      />
    </div>
  {/if}

  {#if shown === "running"}
    <PreviewMessage title={t("preview.making")}>
      <p>{t("preview.makingHint")}</p>
    </PreviewMessage>
  {:else if preview?.files.length}
    {#if shown === "stale"}
      <div class="stale" role="status">
        <p><strong>{t("preview.stale")}</strong> {t("preview.staleHint")}</p>
        {#if editor.remarked.includes(lang)}<p class="why">{t("preview.staleMarks")}</p>{/if}
        <Button size="small" onclick={() => id !== null && renderInBackground(id, lang)}>{t("preview.update")}</Button>
      </div>
    {/if}
    <PreviewPages
      {preview}
      bind:page
      alt={(number) => t("preview.pageAlt", { name: editor.family.name, page: number })}
      around={320}
    />
  {:else if shown === "failed"}
    <PreviewMessage icon="file" title={t("preview.failedShort")}>
      <Button size="small" onclick={() => id !== null && retryRender(id, lang)}>{t("preview.retry")}</Button>
      <p>{t("editor.savedAtOnce")}</p>
    </PreviewMessage>
  {:else}
    <PreviewMessage icon="file" title={t("preview.none")}>
      {#if id === null}
        <p>{t("preview.noneNew")}</p>
      {:else if preview === null}
        <Button size="small" onclick={() => renderInBackground(id, lang)}>{t("preview.make")}</Button>
        <p>{t("editor.savedAtOnce")}</p>
      {/if}
    </PreviewMessage>
  {/if}

  {#if lang && (id !== null || editor.template)}
    <Button onclick={openInWord}>{t("editor.openInWord")}</Button>
  {/if}
</PreviewColumn>

<style>
  .langs {
    display: flex;
    justify-content: center;
  }

  /* Pages made before a change in the profile: a note and the update, above them. */
  .stale {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 6px;
    padding: 8px 10px;
    border-radius: var(--radius);
    background: var(--warn-soft);
    font-size: 12px;
  }

  .stale p {
    margin: 0;
    color: var(--head);
  }

  .stale strong {
    font-weight: 600;
  }

  .stale .why {
    color: var(--muted);
  }

  /* The narrow column: the button wraps instead of widening the column. */
  .stale :global(button) {
    max-width: 100%;
    height: auto;
    min-height: 28px;
    padding-block: 5px;
    line-height: 1.25;
    white-space: normal;
  }
</style>
