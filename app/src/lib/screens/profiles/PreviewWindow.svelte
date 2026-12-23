<!-- A profile's template in large (04-02, 03-02): the preview pages of the chosen language,
     with "Export…" and "Edit" when the screen offers them, and an update for pages made
     before a change in the profile, with its progress and its failure. A language without
     a Word template shows the pages of its theme. -->
<script lang="ts">
  import type { ProfileFamily } from "#lib/api/profile.ts";
  import type { Preview } from "#lib/api/profiles.ts";
  import * as themesApi from "#lib/api/themes.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { profileDetails, profileTitle } from "#lib/profiles/list.ts";
  import {
    imageUrl,
    loadPageThumbs,
    loadPreview,
    previewOf,
    renderInBackground,
    renderOf,
    retryRender,
    thumbOf,
  } from "#lib/profiles.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import PreviewPage from "#lib/ui/PreviewPage.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import { previewState } from "./preview-state";

  interface Props {
    profile: ProfileFamily;
    /** The language shown first; the default one when absent. */
    initialLang?: string;
    onclose: () => void;
    onedit?: () => void;
    onexport?: () => void;
  }

  let { profile, initialLang, onclose, onedit, onexport }: Props = $props();

  let open = $state(true);
  // svelte-ignore state_referenced_locally
  let lang = $state(initialLang ?? profile.default_lang);

  const languages = $derived(Object.keys(profile.variants));
  /** The language has the theme only: its pages are the theme's, made by the CLI. */
  const themed = $derived(!!profile.theme && !profile.variants[lang]?.template);
  let themePages = $state<Preview | null | undefined>(undefined);
  const preview = $derived(themed ? themePages : previewOf(profile.id, lang));
  const render = $derived(renderOf(profile.id, lang));
  const shown = $derived(previewState(preview, render));
  /** The page loaded at full size; the others show their small picture. The first one until another is chosen. */
  let chosen = $state<string | null>(null);
  const activeFile = $derived(preview?.files.find((file) => file === chosen) ?? preview?.files[0]);

  /** The URL of an image file; none for a thumbnail not made yet. */
  const urlOf = (file: string | undefined) => (file ? imageUrl(file) : undefined);

  // The pages after the first show their small picture: made now that the preview is open.
  $effect(() => {
    void loadPageThumbs(preview).catch(() => undefined);
  });

  $effect(() => {
    if (!themed) {
      void loadPreview(profile.id, lang);
      return;
    }
    let current = true;
    themePages = undefined;
    themesApi
      .themePreview(profile, lang)
      .then((made) => current && (themePages = made.value))
      .catch(() => current && (themePages = null));
    return () => {
      current = false;
    };
  });
</script>

<Modal
  bind:open
  title={profile.name}
  fullTitle={profileTitle(profile)}
  subtitle={profileDetails(profile) || undefined}
  width="large"
  {onclose}
>
  {#snippet actions()}
    {#if languages.length > 1}
      <SegmentedControl
        options={languages.map((code) => ({ value: code, label: code.toUpperCase() }))}
        bind:value={lang}
        label={t("profiles.languages")}
      />
    {/if}
    {#if onexport}
      <Button size="small" onclick={onexport}><Icon name="export" size={14} />{t("profiles.export")}</Button>
    {/if}
    {#if onedit}
      <Button size="small" onclick={onedit}><Icon name="pencil" size={14} />{t("profiles.edit")}</Button>
    {/if}
  {/snippet}
  <!-- Above the pages: an update running over them, a failed one, or pages out of date. -->
  {#if render?.status === "running" && preview?.files.length}
    <div class="note" role="status">
      <Spinner label={t("preview.making")} />
      <p><strong>{t("preview.making")}</strong></p>
    </div>
  {:else if render?.status === "failed"}
    <div class="note" role="alert">
      <p><strong>{t("preview.failedShort")}</strong> {render.message}</p>
      <Button size="small" onclick={() => retryRender(profile.id, lang)}>{t("preview.retry")}</Button>
    </div>
  {:else if shown === "stale"}
    <div class="note" role="status">
      <p><strong>{t("preview.stale")}</strong> {t("preview.staleHint")}</p>
      <Button size="small" onclick={() => renderInBackground(profile.id, lang)}>{t("preview.update")}</Button>
    </div>
  {/if}
  <div class="pages">
    {#if preview?.files.length}
      {#each preview.files as file, index (file)}
        <button type="button" class="pick" aria-current={file === activeFile ? "true" : undefined} onclick={() => (chosen = file)}>
          <PreviewPage
            src={urlOf(file === activeFile ? file : thumbOf(preview, index))}
            alt={t("preview.pageAlt", { name: profile.name, page: index + 1 })}
          />
        </button>
      {/each}
    {:else if shown === "running"}
      <Spinner label={t("preview.making")} size="large" />
    {:else if preview === null}
      <p class="none">{t("preview.none")}</p>
    {/if}
  </div>
</Modal>

<style>
  .pages {
    --preview-page: 220px;
    display: flex;
    gap: 16px;
    min-height: 200px;
    padding: 14px;
    overflow-x: auto;
    border-radius: var(--radius);
    background: var(--fill);
  }

  .pick {
    flex: none;
    padding: 0;
    border: 0;
    border-radius: 3px;
    background: none;
    cursor: pointer;
  }

  .pick:focus-visible {
    outline: 2px solid var(--jade);
    outline-offset: 2px;
  }

  /* Centred, but scrollable from the first page when the pages overflow. */
  .pages > :global(:first-child) {
    margin-left: auto;
  }

  .pages > :global(:last-child) {
    margin-right: auto;
  }

  /* A note above the pages: an update running, a failed one, or pages out of date. */
  .note {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    margin-bottom: 10px;
    padding: 8px 12px;
    border-radius: var(--radius);
    background: var(--warn-soft);
    font-size: 12.5px;
  }

  /* The button keeps to the right; a spinner stays next to its text. */
  .note :global(button) {
    margin-left: auto;
  }

  .note p {
    margin: 0;
    color: var(--head);
  }

  .note strong {
    font-weight: 600;
  }

  .none {
    align-self: center;
    color: var(--muted);
  }

  @media (max-width: 1099.98px) {
    .pages {
      --preview-page: 150px;
    }
  }
</style>
