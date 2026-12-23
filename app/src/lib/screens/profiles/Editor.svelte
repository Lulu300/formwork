<!-- The profile editor (05-01 to 05-08): a compact header (back, path, what the profile
     produces, Cancel, Save), the section rail, the section, and the preview. The rail shows
     "Pages" for a Word part and "Appearance" for a theme part, under small WORD and THEME
     labels when the profile has both; the preview column shows the Word template
     or the theme, with a switch when both exist, by the rule of each section (4.2). In a
     narrow window the preview hides behind a button of the header. Leaving with unsaved
     changes asks first (08-08), through the navigation guard. -->
<script lang="ts">
  import { onMount } from "svelte";

  import { commandError } from "#lib/api/results.ts";
  import WarningList from "#lib/components/WarningList.svelte";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t, uiLanguage } from "#lib/i18n/current.svelte.ts";
  import { nav } from "#lib/nav.svelte.ts";
  import type { RenderFailure } from "#lib/profiles/files.ts";
  import { profileDetails } from "#lib/profiles/list.ts";
  import { fieldCounts } from "#lib/profiles/rows.ts";
  import { type Parts } from "#lib/parts.ts";
  import { findProfile, onProfilesChangedOutside, renderOf, renders } from "#lib/profiles.svelte.ts";
  import Banner from "#lib/ui/Banner.svelte";
  import Button from "#lib/ui/Button.svelte";
  import Icon, { type IconName } from "#lib/ui/Icon.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import IconButton from "#lib/ui/IconButton.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";
  import { showToast } from "#lib/ui/toasts.svelte.ts";
  import { ProfileEditor } from "./profile-editor.svelte";
  import { type PreviewPart, type Section, newThemeView, previewRule } from "./preview-state";
  import ReplaceCheck from "./ReplaceCheck.svelte";
  import LoadFailed from "#lib/ui/LoadFailed.svelte";
  import { startFromHandedOver } from "./inspect";
  import { plural } from "./shared";
  import TemplateNote from "./TemplateNote.svelte";
  import TemplatePreview from "./TemplatePreview.svelte";
  import { ownWords, setWords, typographyLinked } from "./theme";
  import { builtInTexts, loadCatalog, releaseThemeData } from "./theme-catalog.svelte";
  import ThemePreview from "./ThemePreview.svelte";

  interface Props {
    /** The installed profile, or `null` for a new one. */
    id: string | null;
  }

  let { id }: Props = $props();

  // svelte-ignore state_referenced_locally
  const editor = new ProfileEditor(id);
  let section = $state<Section>("general");
  /** What the theme preview column keeps when a section swaps it for the Word preview. */
  const themeView = $state(newThemeView());
  let error = $state<string | null>(null);
  let saving = $state(false);
  /**
   * Below this width of the columns, in CSS pixels (a window of about 800), the preview
   * column hides behind a header button. Measured on the columns themselves, which the
   * page margins and the interface size both narrow.
   */
  const NARROW_COLUMNS = 780;
  let columnsWidth = $state(0);
  const narrow = $derived(columnsWidth > 0 && columnsWidth < NARROW_COLUMNS);
  /** The preview column is asked for in a narrow window, where it starts hidden. */
  let previewShown = $state(false);
  const previewHidden = $derived(narrow && !previewShown);
  /** The question asked before leaving, answered by the dialog. */
  let asking = $state<((answer: "save" | "discard" | "stay") => void) | null>(null);
  /** The editor is being left on purpose: the guard lets it go. */
  let leaving = false;

  const title = $derived(editor.isNew ? editor.family.name || t("editor.newTitle") : editor.family.name);
  /** How the header names what a profile produces. */
  const OUTPUTS: Record<Parts, MessageKey> = { word: "parts.word", theme: "parts.theme", "word+theme": "parts.wordAndTheme" };
  const subtitle = $derived(
    profileDetails(editor.family, t(OUTPUTS[editor.parts]), editor.languages.map((lang) => lang.toUpperCase()).join(", ")),
  );
  const counts = $derived(fieldCounts(editor.variant?.fields ?? {}));
  /** A section of the rail; `short` labels a narrow rail when the label is too long for it. */
  interface RailSection {
    id: Section;
    icon: IconName;
    label: MessageKey;
    short?: MessageKey;
    /** The part it edits: under a group label when the profile has both. */
    part?: "word" | "theme";
  }
  const SECTIONS: RailSection[] = [
    { id: "general", icon: "form", label: "editor.general" },
    { id: "fields", icon: "lines", label: "editor.fields" },
    { id: "typography", icon: "letter", label: "editor.typography" },
    { id: "layout", icon: "file", label: "editor.layout", short: "editor.layoutShort", part: "word" },
    { id: "advanced", icon: "control", label: "editor.advanced" },
    { id: "appearance", icon: "palette", label: "editor.appearance", part: "theme" },
  ];
  /** A profile that has a Word template, or a new one that has chosen one. */
  const hasWord = $derived(editor.wordLanguages.length > 0);
  /** The sections of the profile's parts: "Pages" with Word templates, "Appearance" with a theme. */
  const sections = $derived(
    SECTIONS.filter((item) => (item.part !== "word" || hasWord) && (item.part !== "theme" || editor.hasTheme)),
  );
  /** Both parts: their sections come under group labels. */
  const grouped = $derived(hasWord && editor.hasTheme);
  /** The part the preview column shows when the profile has both, chosen by its switch. */
  let previewPart = $state<PreviewPart>("word");
  /** The rules Typographie edits while the language's Word and theme rules are unlinked. */
  let typographyPart = $state<PreviewPart>("word");
  /** Apparence opens scrolled to the texts of the language, from a language card. */
  let toTexts = $state(false);
  const preview = $derived(
    previewRule(section, editor.parts, previewPart, {
      linked: typographyLinked(editor.variant),
      part: typographyPart,
    }),
  );

  /** Opens a section of a part; Apparence on the texts of `lang`. */
  function open(next: "layout" | "appearance", lang?: string) {
    if (lang) {
      editor.lang = lang;
      toTexts = true;
    }
    section = next;
  }

  // The theme names and looks the sections show, in the UI language.
  $effect(() => {
    if (editor.hasTheme) loadCatalog(uiLanguage());
  });

  // The profile changed by the CLI, the MCP server or another window: the editor reloads it,
  // or keeps the unsaved changes and says so. A removed profile closes the editor unless it
  // holds unsaved input.
  onMount(() =>
    onProfilesChangedOutside((changed) => {
      if (editor.id === null || !changed.has(editor.id)) return;
      if (editor.outside(findProfile(editor.id))) {
        showToast({ message: t("editor.removedClosed", { name: editor.family.name }) });
        void leave();
      }
    }),
  );

  // A template replaced earlier and not kept yet shows its check again (TPL-23).
  onMount(() => void attempt(() => editor.loadPending()));

  // A new profile started from the inspection of a template starts from that file.
  onMount(() => void attempt(() => startFromHandedOver(editor)));

  // The theme catalog and words are kept only while an editor shows them.
  onMount(() => releaseThemeData);

  // A fix of the check opens the section that makes it.
  $effect(() => {
    const focus = editor.focus;
    if (focus) section = focus.kind === "field" ? "fields" : "general";
  });

  // A section of a part the profile no longer has gives way to General.
  $effect(() => {
    if (!sections.some((item) => item.id === section)) section = "general";
  });
  /** The languages whose preview is being made. */
  const rendering = $derived(
    editor.id === null
      ? []
      : editor.languages.filter((lang) => renderOf(editor.id ?? "", lang)?.status === "running"),
  );
  /** The failures whose window the user closed; a new failure is a new state. */
  let dismissed = $state.raw<RenderFailure[]>([]);
  /**
   * The first failed preview of this profile, until the user closes its window. Its window
   * stays open while the preview is made again, until it is made or fails anew.
   */
  const failed = $derived.by(() => {
    for (const [key, state] of renders) {
      const failure = state.status === "failed" ? state : state.retrying;
      if (key.startsWith(`${editor.id}/`) && failure && !dismissed.includes(failure)) {
        return { lang: key.slice(key.lastIndexOf("/") + 1), failure, retrying: state.status === "running" };
      }
    }
    return undefined;
  });

  $effect(() =>
    nav.block(async () => {
      if (leaving || !editor.dirty) return true;
      const answer = await new Promise<"save" | "discard" | "stay">((resolve) => (asking = resolve));
      asking = null;
      if (answer === "discard") return true;
      return answer === "save" ? save(false) : false;
    }, "profiles"),
  );

  /** Saves the profile; with `leave`, goes back to the list after. Returns whether it saved. */
  async function save(leave: boolean): Promise<boolean> {
    error = null;
    saving = true;
    try {
      const result = await editor.save();
      if (result === null) return false;
      if ("message" in result) {
        error = t("error.prefix", { message: result.message });
        return false;
      }
      if ("key" in result) {
        section = "fields";
        error = t(result.key, result.params);
        return false;
      }
      showToast({ message: t(editor.isNew ? "editor.created" : "editor.saved", { name: result.saved.name }) });
      if (leave) {
        leaving = true;
        await nav.back("profiles");
      }
      return true;
    } finally {
      saving = false;
    }
  }

  /** Runs an action that can fail, showing its error. */
  async function attempt(action: () => Promise<unknown>): Promise<void> {
    error = null;
    try {
      await action();
    } catch (e) {
      error = t("error.prefix", { message: commandError(e).message });
    }
  }

  /** Leaves the editor without asking: after the profile is deleted. */
  async function leave() {
    leaving = true;
    await nav.back("profiles");
  }
</script>

<div class="screen editor">
  <header class="card head">
    <IconButton icon="chevron-left" label={t("editor.back")} onclick={() => nav.back("profiles")} />
    <nav class="path" aria-label={t("editor.path")}>
      <span class="crumb">{t("tabs.profiles")}</span>
      <span class="slash" aria-hidden="true">/</span>
      <h2>{title}</h2>
    </nav>
    {#if editor.isNew}
      <span class="draft">{t("editor.draft")}</span>
    {:else}
      <span class="subtitle">{subtitle}</span>
    {/if}
    <div class="buttons">
      {#if narrow}
        <span class="preview-toggle">
          <IconButton
            icon="eye"
            label={t("preview.heading")}
            aria-pressed={previewShown}
            onclick={() => (previewShown = !previewShown)}
          />
        </span>
      {/if}
      <Button onclick={() => nav.back("profiles")}>{t("dialog.cancel")}</Button>
      <Button variant="primary" disabled={!editor.canSave || saving} onclick={() => save(true)}>
        {t("editor.save")}
      </Button>
    </div>
  </header>

  <div class="columns" class:preview-hidden={previewHidden} bind:clientWidth={columnsWidth}>
    <nav class="card rail" aria-label={t("editor.sections")}>
      {#each sections as item (item.id)}
        {#if grouped && item.part}
          <span class="group">
            <Icon name={item.part === "word" ? "file" : "palette"} size={10} />{t(item.part === "word" ? "parts.word" : "parts.theme")}
          </span>
        {/if}
        <button
          type="button"
          class="section"
          data-section={item.id}
          aria-current={section === item.id ? "page" : undefined}
          onclick={() => (section = item.id)}
        >
          <Icon name={item.icon} size={18} />
          <span class="label" title={t(item.label)}>
            {#if item.short}
              <span class="short">{t(item.short)}</span><span class="full">{t(item.label)}</span>
            {:else}
              {t(item.label)}
            {/if}
          </span>
          <span class="summary">
            {#if item.id === "general"}
              {t("editor.generalSummary")}
            {:else if item.id === "fields"}
              {t("editor.fieldsSummary", {
                fields: plural(counts.all, "editor.fieldsOne", "editor.fieldsOther"),
                disabled: plural(counts.disabled, "editor.disabledOne", "editor.disabledOther"),
              })}
            {:else if item.id === "typography"}
              {t("editor.typographySummary")}
            {:else if item.id === "layout"}
              {t("editor.layoutSummary")}
            {:else if item.id === "advanced"}
              {t("editor.advancedSummary")}
            {:else}
              {t("editor.appearanceSummary")}
            {/if}
          </span>
        </button>
      {/each}
    </nav>

    <main class="card content">
      {#if rendering.length > 0}
        <div class="banner">
          <Spinner label={t("preview.making")} />
          <p>
            <strong>{t("preview.preparing", { lang: rendering.map((l) => l.toUpperCase()).join(", ") })}</strong>
            · {t("preview.preparingHint")}
          </p>
        </div>
      {/if}
      {#if error}<Banner tone="error">{error}</Banner>{/if}
      {#if editor.elsewhere}
        <Banner tone="warn" centred>
          {t(editor.elsewhere === "removed" ? "editor.removedElsewhere" : "editor.elsewhere")}
          {#snippet action()}
            {#if editor.elsewhere === "changed"}
              <Button onclick={() => editor.reload()}>{t("editor.reload")}</Button>
            {/if}
          {/snippet}
        </Banner>
      {/if}
      <ReplaceCheck {editor} {attempt} />
      <TemplateNote {editor} toFields={section === "fields" ? null : () => (section = "fields")} />
      <WarningList warnings={editor.warnings} />
      {#if editor.missing}
        <Banner tone="error">{t("editor.missing", { id: id ?? "" })}</Banner>
      {:else if section === "general"}
        {#await import("./GeneralTab.svelte")}
          <Spinner label={t("editor.loading")} />
        {:then { default: GeneralTab }}
          <GeneralTab {editor} {attempt} onremoved={leave} onsection={open} />
        {:catch}
          <Banner tone="error">{t("editor.loadFailed")}</Banner>
        {/await}
      {:else if section === "fields"}
        {#await import("./FieldsTab.svelte")}
          <Spinner label={t("editor.loading")} />
        {:then { default: FieldsTab }}
          <FieldsTab {editor} {attempt} />
        {:catch}
          <Banner tone="error">{t("editor.loadFailed")}</Banner>
        {/await}
      {:else if section === "typography"}
        {#await import("./TypographyTab.svelte")}
          <Spinner label={t("editor.loading")} />
        {:then { default: TypographyTab }}
          <TypographyTab {editor} {attempt} bind:part={typographyPart} />
        {:catch}
          <Banner tone="error">{t("editor.loadFailed")}</Banner>
        {/await}
      {:else if section === "layout"}
        {#await import("./LayoutTab.svelte")}
          <Spinner label={t("editor.loading")} />
        {:then { default: LayoutTab }}
          <LayoutTab {editor} {attempt} />
        {:catch}
          <Banner tone="error">{t("editor.loadFailed")}</Banner>
        {/await}
      {:else if section === "advanced"}
        {#await import("./AdvancedTab.svelte")}
          <Spinner label={t("editor.loading")} />
        {:then { default: AdvancedTab }}
          <AdvancedTab {editor} {attempt} />
        {:catch}
          <Banner tone="error">{t("editor.loadFailed")}</Banner>
        {/await}
      {:else}
        {#await import("./AppearanceTab.svelte")}
          <Spinner label={t("editor.loading")} />
        {:then { default: AppearanceTab }}
          <AppearanceTab {editor} {attempt} bind:toTexts />
        {:catch}
          <Banner tone="error">{t("editor.loadFailed")}</Banner>
        {/await}
      {/if}
    </main>

    {#if !previewHidden}
      {#snippet partSwitch()}
        <SegmentedControl
          options={[
            { value: "word", label: t("parts.word") },
            { value: "theme", label: t("parts.theme") },
          ]}
          bind:value={previewPart}
          label={t("preview.part")}
        />
      {/snippet}
      {@const switcher = preview.switcher ? partSwitch : undefined}
      {#if preview.part === "word"}
        <TemplatePreview {editor} {attempt} {switcher} />
      {:else}
        <ThemePreview {editor} view={themeView} {switcher} />
      {/if}
    {/if}
  </div>
</div>

{#if editor.wordsFor !== null}
  {#await import("./ThemeWordsDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: ThemeWordsDialog }}
    <ThemeWordsDialog
      name={editor.family.name}
      languages={editor.languages}
      lang={editor.wordsFor}
      words={Object.fromEntries(editor.languages.map((lang) => [lang, ownWords(editor.family, lang)]))}
      onapply={(words) => {
        for (const [lang, own] of Object.entries(words)) setWords(editor.family, lang, own, builtInTexts(lang));
      }}
      onclose={() => (editor.wordsFor = null)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if editor.textsFor !== null && editor.id !== null}
  {#await import("./TemplateTextsDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: TemplateTextsDialog }}
    <TemplateTextsDialog {editor} id={editor.id} lang={editor.textsFor} onclose={() => (editor.textsFor = null)} />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if asking}
  {@const answer = asking}
  {#await import("./UnsavedDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: UnsavedDialog }}
    <UnsavedDialog name={editor.family.name} changes={editor.changes} isNew={editor.isNew} onanswer={answer} />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if failed}
  {@const { lang, failure, retrying } = failed}
  {#await import("./PreviewFailed.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: PreviewFailed }}
    <PreviewFailed
      {lang}
      message={failure.message}
      detail={failure.detail}
      {retrying}
      again={failure.again === true}
      id={editor.id ?? ""}
      onclose={() => (dismissed = [...dismissed, failure])}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

<style>
  .editor {
    height: 100%;
    min-height: 0;
  }

  .card {
    border-radius: var(--radius-card);
    background: var(--card);
    box-shadow: var(--shadow-card);
  }

  .head {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px 14px;
    padding: 9px 12px 9px 8px;
  }

  .path {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  .crumb {
    color: var(--muted);
    font-size: 13px;
  }

  .slash {
    color: var(--muted);
  }

  h2 {
    margin: 0;
    overflow: hidden;
    color: var(--title);
    font-size: 17px;
    font-weight: 500;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .draft {
    flex: none;
    padding: 1px 7px;
    border-radius: 9px;
    background: var(--warn-soft);
    color: var(--warn);
    font-size: 11px;
    font-weight: 600;
  }

  .subtitle {
    min-width: 0;
    overflow: hidden;
    color: var(--muted);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .buttons {
    display: flex;
    flex: none;
    align-items: center;
    gap: 8px;
    margin-left: auto;
  }

  .preview-toggle {
    display: flex;
  }

  .preview-toggle :global([aria-pressed="true"]) {
    border-color: var(--jade-edge);
    background: var(--jade-tint);
    color: var(--title);
  }

  .columns {
    display: grid;
    flex: 1;
    grid-template-columns: var(--nav-rail) minmax(0, 1fr) var(--preview-col);
    gap: var(--gap);
    min-height: 0;
  }

  /* Narrow window: the preview column gives its room to the section until it is asked for. */
  .columns.preview-hidden {
    grid-template-columns: var(--nav-rail) minmax(0, 1fr);
  }

  .rail {
    display: flex;
    flex-direction: column;
    gap: 4px;
    align-self: start;
    padding: 6px;
  }

  .group {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    margin: 6px 4px 0;
    padding-top: 7px;
    border-top: 1px solid var(--rule);
    color: var(--muted);
    font-size: 9.5px;
    font-weight: 700;
    letter-spacing: 0.1em;
    text-transform: uppercase;
  }

  .section {
    display: grid;
    justify-items: center;
    gap: 3px;
    padding: 8px 4px;
    border: 0;
    border-radius: var(--radius);
    background: none;
    color: var(--muted);
    font-size: 11.5px;
    cursor: pointer;
  }

  .section:hover {
    background: var(--hover);
    color: var(--head);
  }

  .section[aria-current="page"] {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--title);
  }

  .label {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .summary,
  .full {
    display: none;
  }

  .content {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
    padding: 0 18px 18px;
    overflow: auto;
  }

  .banner {
    position: sticky;
    top: 0;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0 -18px;
    padding: 8px 18px;
    border-bottom: 1px solid var(--rule);
    background: var(--jade-tint);
    font-size: 12.5px;
  }

  .banner p {
    margin: 0;
  }

  .banner strong {
    font-weight: 600;
  }

  .content > :global(:first-child:not(.banner)) {
    margin-top: 16px;
  }

  @media (max-width: 1099.98px) {
    .subtitle,
    .crumb,
    .slash {
      display: none;
    }

    .section {
      padding: 8px 2px;
      font-size: 10px;
    }
  }

  @media (min-width: 1440px) {
    .section {
      grid-template-columns: 20px minmax(0, 1fr);
      justify-items: start;
      gap: 0 10px;
      padding: 10px 12px;
      text-align: left;
    }

    .section :global(svg) {
      grid-row: span 2;
      align-self: center;
    }

    .label {
      color: var(--head);
      font-size: 13.5px;
      font-weight: 500;
    }

    .short {
      display: none;
    }

    .full {
      display: inline;
    }

    .summary {
      display: block;
      color: var(--muted);
      font-size: 11.5px;
    }
  }
</style>
