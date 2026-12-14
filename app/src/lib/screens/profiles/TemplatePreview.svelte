<!-- The template preview column of the editor: the language pills of the languages with a
     Word template, the page shown, the page thumbnails and "Open in Word". A language whose
     preview is being made has a dot. A preview, once made, is saved at once in the profile;
     pages made before a change in the profile say so and offer an update, and say why when
     the last save marked the template again (TPL-29). A profile with a
     theme too puts the Word / Theme switch in the heading. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import * as api from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import {
    imageUrl,
    loadPageThumbs,
    loadPreview,
    previewOf,
    renderInBackground,
    renderOf,
    retryRender,
    thumbOf,
  } from "$lib/profiles.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import LangPills from "$lib/ui/LangPills.svelte";
  import { picture } from "$lib/ui/picture.svelte";
  import PreviewPage from "$lib/ui/PreviewPage.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import { previewState } from "./preview-state";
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

  // The pager strip shows small pictures: the pages after the first get theirs now.
  $effect(() => {
    void loadPageThumbs(preview).catch(() => undefined);
  });

  /** Opens the template of the shown language in Word: a copy for an installed profile. */
  const openInWord = () =>
    attempt(async () => {
      const file = id === null ? editor.template?.file : await api.templateCopy(id, lang);
      if (file) await api.openPath(file);
    });
</script>

<aside class="column" aria-label={t("preview.heading")}>
  <div class="head">
    <h3>{t(switcher || languages.length === 0 ? "preview.short" : "preview.heading")}</h3>
    {@render switcher?.()}
  </div>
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
    <div class="state">
      <Spinner label={t("preview.making")} size="large" />
      <strong>{t("preview.making")}</strong>
      <p>{t("preview.makingHint")}</p>
    </div>
  {:else if preview?.files.length}
    {#if shown === "stale"}
      <div class="stale" role="status">
        <p><strong>{t("preview.stale")}</strong> {t("preview.staleHint")}</p>
        {#if editor.remarked.includes(lang)}<p class="why">{t("preview.staleMarks")}</p>{/if}
        <Button size="small" onclick={() => id !== null && renderInBackground(id, lang)}>{t("preview.update")}</Button>
      </div>
    {/if}
    <div class="page">
      <PreviewPage src={imageUrl(preview.files[page])} alt={t("preview.pageAlt", { name: editor.family.name, page: page + 1 })} />
    </div>
    <div class="pager">
      <IconButton icon="chevron-left" label={t("preview.previous")} size="small" disabled={page === 0} onclick={() => (page -= 1)} />
      <span>{t("preview.page", { page: page + 1, pages: preview.pages })}</span>
      <IconButton
        icon="chevron-right"
        label={t("preview.next")}
        size="small"
        disabled={page >= preview.files.length - 1}
        onclick={() => (page += 1)}
      />
    </div>
    <div class="thumbs">
      {#each preview.files as file, index (file)}
        <button
          type="button"
          class="thumb"
          aria-current={index === page ? "true" : undefined}
          aria-label={t("preview.goTo", { page: index + 1 })}
          onclick={() => (page = index)}
        >
          {#if thumbOf(preview, index)}
            <img
              {@attach picture(imageUrl(thumbOf(preview, index) ?? file))}
              alt=""
              draggable="false"
              loading="lazy"
              decoding="async"
            />
          {/if}
        </button>
      {/each}
    </div>
  {:else}
    <div class="state empty">
      <Icon name="file" size={26} />
      {#if shown === "failed"}
        <strong>{t("preview.failedShort")}</strong>
        <Button size="small" onclick={() => id !== null && retryRender(id, lang)}>{t("preview.retry")}</Button>
        <p>{t("editor.savedAtOnce")}</p>
      {:else}
        <strong>{t("preview.none")}</strong>
        {#if id === null}
          <p>{t("preview.noneNew")}</p>
        {:else if preview === null}
          <Button size="small" onclick={() => renderInBackground(id, lang)}>{t("preview.make")}</Button>
          <p>{t("editor.savedAtOnce")}</p>
        {/if}
      {/if}
    </div>
  {/if}

  {#if lang && (id !== null || editor.template)}
    <Button onclick={openInWord}>{t("editor.openInWord")}</Button>
  {/if}
</aside>

<style>
  .column {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 10px;
    min-height: 0;
    padding: 12px;
    overflow: auto;
    border-radius: var(--radius-card);
    background: var(--card);
    box-shadow: var(--shadow-card);
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 8px;
  }

  h3 {
    margin: 0;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .langs {
    display: flex;
    justify-content: center;
  }

  .page {
    --preview-page: min(100%, calc((100dvh - 320px) / 1.414));
    display: flex;
    justify-content: center;
  }

  .pager {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--muted);
    font-size: 12.5px;
  }

  .thumbs {
    display: flex;
    justify-content: center;
    gap: 6px;
  }

  .thumb {
    position: relative;
    width: 36px;
    aspect-ratio: 1 / 1.414;
    padding: 0;
    overflow: hidden;
    border: 0;
    border-radius: 2px;
    background: var(--paper);
    box-shadow: 0 0 0 1px var(--paper-edge);
    cursor: pointer;
  }

  .thumb::after {
    content: "";
    position: absolute;
    inset: 0;
    background: var(--paper-dim);
    pointer-events: none;
  }

  .thumb[aria-current="true"] {
    box-shadow: 0 0 0 2px var(--jade);
  }

  .thumb img {
    display: block;
    width: 100%;
    height: 100%;
    object-fit: contain;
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

  .state {
    display: flex;
    flex: 1;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    min-height: 180px;
    padding: 14px;
    text-align: center;
  }

  .state.empty {
    border: 1.5px dashed var(--line-in);
    border-radius: var(--radius);
    color: var(--muted);
  }

  .state strong {
    color: var(--head);
    font-size: 13px;
    font-weight: 600;
  }

  .state p {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }
</style>
