<!-- The theme preview column of the editor: PDF or web page, the language pills,
     the page shown and its thumbnails. It follows the profile as edited, a moment after
     each change: the `formwork` CLI renders the pages and the web page, so the app links no
     Typst. The web page shows in a sandboxed frame that runs no script and loads nothing:
     its fonts and pictures are inside it. -->
<script lang="ts">
  import type { Snippet } from "svelte";
  import type { Attachment } from "svelte/attachments";

  import * as resultsApi from "#lib/api/results.ts";
  import * as themesApi from "#lib/api/themes.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { imageUrl } from "#lib/profiles.svelte.ts";
  import Icon from "#lib/ui/Icon.svelte";
  import LangPills from "#lib/ui/LangPills.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import type { ThemeView } from "./preview-state";
  import PreviewColumn from "./PreviewColumn.svelte";
  import PreviewMessage from "./PreviewMessage.svelte";
  import PreviewPages from "./PreviewPages.svelte";
  import { nav } from "#lib/nav.svelte.ts";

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
  /**
   * The same for the web page, which carries its fonts inside it (WOFF2 as base64): each
   * render leaves that data in the caches of the web view, so a burst of edits makes one.
   */
  const PAGE_DEBOUNCE = 1200;

  let busy = $state(false);
  let failure = $state<string | null>(null);

  const lang = $derived(editor.languages.includes(editor.lang) ? editor.lang : editor.family.default_lang);

  $effect(() => {
    // Read here so that a change renders again; the text of the draft is made after the pause.
    const draft = editor.themeDraft(lang);
    const code = lang;
    const shown = view.mode;
    if (!draft || !code) return;
    let current = true;
    busy = true;
    const timer = setTimeout(async () => {
      try {
        // A change that leaves the draft the same (e.g. undone before it rendered) renders nothing.
        const key = `${shown}\n${code}\n${JSON.stringify(draft)}`;
        if (view.rendered === key) return;
        if (shown === "pdf") {
          const made = await themesApi.themePreview(draft, code);
          if (!current) return;
          view.preview = made.value;
          view.warnings = made.warnings;
        } else {
          const made = await themesApi.themePage(draft, code);
          if (!current) return;
          view.web = { file: made.value, at: Date.now() };
          view.warnings = made.warnings;
        }
        view.rendered = key;
        failure = null;
      } catch (e) {
        if (current) failure = resultsApi.commandError(e).message;
      } finally {
        if (current) busy = false;
      }
    }, shown === "page" ? PAGE_DEBOUNCE : DEBOUNCE);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  let frame = $state<HTMLIFrameElement>();

  // A page rendered again replaces the one in the frame, without a history entry of its own.
  $effect(() => {
    const web = view.web;
    if (!frame || !web) return;
    const url = `${imageUrl(web.file)}?at=${web.at}`;
    try {
      frame.contentWindow?.location.replace(url);
    } catch {
      frame.src = url;
    }
  });

  /** Blanks a frame the moment it leaves, not when the garbage collector gets to it. */
  const blankOnLeave: Attachment<HTMLIFrameElement> = (element) => () => {
    element.src = "about:blank";
  };

  // A language of its own starts at its first page; coming back to the column keeps the page.
  // svelte-ignore state_referenced_locally
  let previousLang = lang;
  $effect(() => {
    if (lang === previousLang) return;
    previousLang = lang;
    view.page = 0;
  });
</script>

<PreviewColumn
  label={t("themePreview.heading")}
  title={t(switcher ? "preview.short" : "themePreview.heading")}
  {switcher}
>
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
    <PreviewMessage icon="warn" title={t("themePreview.failed")}>
      <p>{failure}</p>
    </PreviewMessage>
  {:else if view.mode === "pdf" && view.preview?.files.length}
    <PreviewPages
      preview={view.preview}
      bind:page={view.page}
      alt={(number) => t("themePreview.pageAlt", { name: editor.family.name, page: number })}
      around={340}
      {busy}
    />
  {:else if view.mode === "page" && view.web}
    <div class="web" class:busy>
      <!-- Blank while another tab is shown: a hidden frame would keep the page in memory. -->
      {#if nav.tab === "profiles"}<iframe
        bind:this={frame}
        {@attach blankOnLeave}
        sandbox=""
        referrerpolicy="no-referrer"
        title={t("themePreview.frame", { name: editor.family.name })}
      ></iframe>{/if}
    </div>
  {:else}
    <PreviewMessage title={t("themePreview.making")} />
  {/if}

  {#each view.warnings as warning, index (index)}
    <p class="warning"><Icon name="warn" size={13} /><span>{warning.message}</span></p>
  {/each}
  <p class="note">{t("themePreview.note")}</p>
</PreviewColumn>

<style>
  .modes,
  .langs {
    display: flex;
  }

  .langs {
    justify-content: center;
  }

  .busy {
    opacity: 0.6;
  }

  /* The page laid out at twice the column's width, shown at half size: the layout of a narrow
     window, not of a phone. (`zoom: 0.5` on the frame shrinks its box but not the page
     in it, in WebKit.) */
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
