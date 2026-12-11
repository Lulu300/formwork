<!-- The theme preview column of the editor (V4-D12): PDF or web page, the language pills,
     the page shown and its thumbnails. It follows the profile as edited, a moment after
     each change: the `formwork` CLI renders the pages and the web page, so the app links no
     Typst. The web page shows in a sandboxed frame that runs no script and loads nothing:
     its fonts and pictures are inside it. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import * as api from "$lib/api";
  import { t } from "$lib/i18n/current.svelte";
  import { imageUrl } from "$lib/profiles.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import LangPills from "$lib/ui/LangPills.svelte";
  import { picture } from "$lib/ui/picture.svelte";
  import PreviewPage from "$lib/ui/PreviewPage.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import type { ThemeView } from "./preview-state";
  import { nav } from "$lib/nav.svelte";

  interface Props {
    editor: ProfileEditor;
    /** What the column keeps across section switches. */
    view: ThemeView;
    /** The Word / Theme switch, beside the heading. */
    switcher?: Snippet;
  }

  let { editor, view, switcher }: Props = $props();

  /** How long the preview waits after a change before it renders, in milliseconds. */
  const DEBOUNCE = 350;

  let busy = $state(false);
  let failure = $state<string | null>(null);

  const lang = $derived(editor.languages.includes(editor.lang) ? editor.lang : editor.family.default_lang);
  /** The theme and the shown variant as edited, as text: a change that leaves it the same renders nothing. */
  const draft = $derived(JSON.stringify(editor.themeDraft(lang)));

  $effect(() => {
    const json = draft;
    const code = lang;
    const shown = view.mode;
    const key = `${shown}\n${code}\n${json}`;
    if (json === "null" || !code) return;
    // Already shown (e.g. a change undone before it rendered): the cleanup of the run
    // that set `busy` cancelled its timer, so nothing else will clear it.
    if (view.rendered === key) {
      busy = false;
      return;
    }
    let current = true;
    busy = true;
    const timer = setTimeout(async () => {
      try {
        const family = JSON.parse(json) as api.ProfileFamily;
        if (shown === "pdf") {
          const made = await api.themePreview(family, code);
          if (!current) return;
          view.preview = made.value;
          view.warnings = made.warnings;
        } else {
          const made = await api.themePage(family, code);
          if (!current) return;
          view.web = { file: made.value, at: Date.now() };
          view.warnings = made.warnings;
        }
        view.rendered = key;
        failure = null;
      } catch (e) {
        if (current) failure = api.commandError(e).message;
      } finally {
        if (current) busy = false;
      }
    }, DEBOUNCE);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  // A language of its own starts at its first page; coming back to the column keeps the page.
  // svelte-ignore state_referenced_locally
  let previousLang = lang;
  $effect(() => {
    if (lang === previousLang) return;
    previousLang = lang;
    view.page = 0;
  });

  const files = $derived(view.preview?.files ?? []);
  const shownPage = $derived(Math.min(view.page, Math.max(files.length - 1, 0)));
</script>

<aside class="column" aria-label={t("themePreview.heading")}>
  <div class="head">
    <h3>{t(switcher ? "preview.short" : "themePreview.heading")}</h3>
    {@render switcher?.()}
  </div>
  <div class="modes">
    <SegmentedControl
      options={[
        { value: "pdf", label: t("themePreview.pdf") },
        { value: "page", label: t("themePreview.page") },
      ]}
      bind:value={view.mode}
      label={t("themePreview.mode")}
    />
  </div>
  {#if editor.languages.length > 1}
    <div class="langs">
      <LangPills
        languages={editor.languages}
        selected={lang}
        onselect={(code) => (editor.lang = code)}
        label={t("profiles.languages")}
      />
    </div>
  {/if}

  {#if failure}
    <div class="state empty">
      <Icon name="warn" size={22} />
      <strong>{t("themePreview.failed")}</strong>
      <p>{failure}</p>
    </div>
  {:else if view.mode === "pdf" && files.length > 0}
    <div class="page" class:busy>
      <PreviewPage
        src={imageUrl(files[shownPage])}
        alt={t("themePreview.pageAlt", { name: editor.family.name, page: shownPage + 1 })}
      />
    </div>
    <div class="pager">
      <IconButton icon="chevron-left" label={t("preview.previous")} size="small" disabled={shownPage === 0} onclick={() => (view.page = shownPage - 1)} />
      <span>{t("preview.page", { page: shownPage + 1, pages: view.preview?.pages ?? files.length })}</span>
      <IconButton
        icon="chevron-right"
        label={t("preview.next")}
        size="small"
        disabled={shownPage >= files.length - 1}
        onclick={() => (view.page = shownPage + 1)}
      />
    </div>
    <div class="thumbs">
      {#each files as file, index (file)}
        <button
          type="button"
          class="thumb"
          aria-current={index === shownPage ? "true" : undefined}
          aria-label={t("preview.goTo", { page: index + 1 })}
          onclick={() => (view.page = index)}
        >
          <img
            {@attach picture(imageUrl(view.preview?.thumbs?.[index] ?? file))}
            alt=""
            draggable="false"
            loading="lazy"
            decoding="async"
          />
        </button>
      {/each}
    </div>
  {:else if view.mode === "page" && view.web}
    <div class="web" class:busy>
      <!-- Blank while another tab is shown: a hidden frame would keep the page in memory. -->
      {#if nav.tab === "profiles"}<iframe
        sandbox=""
        referrerpolicy="no-referrer"
        src={`${imageUrl(view.web.file)}?at=${view.web.at}`}
        title={t("themePreview.frame", { name: editor.family.name })}
      ></iframe>{/if}
    </div>
  {:else}
    <div class="state">
      <Spinner label={t("themePreview.making")} size="large" />
      <strong>{t("themePreview.making")}</strong>
    </div>
  {/if}

  {#each view.warnings as warning, index (index)}
    <p class="warning"><Icon name="warn" size={13} /><span>{warning.message}</span></p>
  {/each}
  <p class="note">{t("themePreview.note")}</p>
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

  .modes,
  .langs {
    display: flex;
  }

  .langs {
    justify-content: center;
  }

  .page {
    --preview-page: min(100%, calc((100dvh - 340px) / 1.414));
    display: flex;
    justify-content: center;
    transition: opacity 0.15s;
  }

  .busy {
    opacity: 0.6;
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

  /* The page at twice the column's width, shown at half size: the layout of a narrow
     window, not of a phone. */
  .web {
    position: relative;
    flex: 1;
    min-height: 260px;
    overflow: hidden;
    border-radius: 3px;
    box-shadow: 0 0 0 1px var(--paper-edge);
    transition: opacity 0.15s;
  }

  iframe {
    position: absolute;
    top: 0;
    left: 0;
    width: 200%;
    height: 200%;
    border: 0;
    background: #fff;
    transform: scale(0.5);
    transform-origin: 0 0;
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
    overflow-wrap: anywhere;
  }

  .warning {
    display: flex;
    gap: 6px;
    margin: 0;
    color: var(--muted);
    font-size: 11.5px;
  }

  .warning :global(svg) {
    flex: none;
    margin-top: 1px;
    color: var(--warn);
  }

  .note {
    margin: auto 0 0;
    color: var(--muted);
    font-size: 11.5px;
    text-align: center;
  }
</style>
