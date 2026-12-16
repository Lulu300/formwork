<!-- The Appearance tab of the editor (V4-D12), in two blocks (4.2). "For every language":
     the look of the theme part, for the PDF and the web page of every language: the
     built-in theme it starts from, the accent, the fonts (shipped ones first), the logo, the
     cover, the table of contents, the heading numbers, the page size, the web page's
     colours and fonts, and advanced custom Typst and CSS. "Texts of the language": what the
     theme writes in the language that the shared Variante selector shows (its five texts,
     taken from the default language until set) and the way to its words. Then removing the
     theme. A setting back at the base theme's value is left unset, so it follows the base.
     The logo, the custom files and removing the theme are saved at once; the rest waits for
     Save. -->
<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";

  import * as api from "$lib/api";
  import type { MessageKey } from "$lib/i18n";
  import { fieldLabel, t } from "$lib/i18n/current.svelte";
  import { DEFAULT_THEME } from "$lib/parts";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import Menu from "$lib/ui/Menu.svelte";
  import { picture } from "$lib/ui/picture.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Switch from "$lib/ui/Switch.svelte";
  import { imageUrl, languageInText } from "$lib/profiles.svelte";
  import { confirm } from "$lib/ui/alerts.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";
  import { drops, takeDrops } from "./drops.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import { plural } from "./shared";
  import {
    baseOf,
    fontList,
    fontOptions,
    inherits,
    isAccent,
    LOGO_EXTENSIONS,
    MAX_TOC_DEPTH,
    PROSE_TEXTS,
    same,
    setText,
    setThemePdf,
    swatches,
    textOf,
    textPlaceholder,
    type ThemeText,
    THEME_TEXTS,
    themeFileName,
  } from "./theme";
  import { staleSystemFonts, themes, useSystemFonts } from "./theme-catalog.svelte";
  import ThemeGallery from "./ThemeGallery.svelte";
  import VariantSwitch from "./VariantSwitch.svelte";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
    /** Opens the tab scrolled to the texts of the language; cleared once there. */
    toTexts: boolean;
  }

  let { editor, attempt, toTexts = $bindable() }: Props = $props();

  const part = $derived(editor.family.theme);
  const base = $derived(baseOf(part, themes.catalog));
  const accent = $derived(part?.accent ?? base?.accent ?? "");
  /** The hex field: what is typed, until it is a colour. */
  let typed = $state<string | null>(null);
  /** The language whose texts are shown: the one of the shared Variante selector. */
  const shownLang = $derived(editor.languages.includes(editor.lang) ? editor.lang : editor.family.default_lang);
  /** Logo and custom files go into the installed profile: a new one is saved first. */
  const installed = $derived(editor.id !== null);
  const rows = $derived(editor.rows[shownLang] ?? []);
  /** The languages without a Word template: the theme cannot be removed while there are some. */
  const themeOnly = $derived(editor.languages.filter((lang) => !editor.family.variants[lang]?.template));
  let textsBlock = $state<HTMLElement>();

  // A language card's "Texts…" opens the tab on that language's texts.
  $effect(() => {
    if (!toTexts || !textsBlock) return;
    textsBlock.scrollIntoView({ block: "start" });
    toTexts = false;
  });
  /** The logo as a file the window shows, read again when the theme names another. */
  let logoFile = $state<string | null>(null);

  $effect(() => {
    const id = editor.id;
    void part?.logo;
    if (id === null || !part?.logo) {
      logoFile = null;
      return;
    }
    let current = true;
    api
      .themeLogo(id)
      .then((file) => current && (logoFile = file))
      .catch(() => current && (logoFile = null));
    return () => {
      current = false;
    };
  });

  // The fonts of this computer are read when a font menu opens; fonts installed while the
  // window was away show at the next opening.
  const loadFonts = useSystemFonts();
  $effect(() => {
    const stop = api.onFocusBack(staleSystemFonts);
    return () => void stop.then((unlisten) => unlisten());
  });

  $effect(() =>
    takeDrops((paths) => {
      const logo = paths.find((path) => LOGO_EXTENSIONS.some((ext) => path.toLowerCase().endsWith(`.${ext}`)));
      if (logo && installed) void attempt(() => editor.setThemeFile("logo", logo));
    }),
  );

  /**
   * Sets one setting of the theme part, or unsets it when it is back at `fallback`, the
   * base theme's value: it then follows the base.
   */
  function set<K extends keyof api.ThemeRecord>(key: K, value: api.ThemeRecord[K], fallback?: api.ThemeRecord[K]) {
    if (!part) return;
    if (value === undefined || value === fallback) delete part[key];
    else part[key] = value;
  }

  /** Sets a setting of one of the theme's records (`fonts`, `toc`, `html`), unset at `fallback`. */
  function setIn(record: "fonts" | "toc" | "html", key: string, value: unknown, fallback?: unknown) {
    if (!part) return;
    const next: Record<string, unknown> = { ...part[record] };
    if (value === fallback) delete next[key];
    else next[key] = value;
    if (Object.keys(next).length > 0) part[record] = next as never;
    else delete part[record];
  }

  function setAccent(colour: string) {
    typed = null;
    set("accent", same(colour, base?.accent) ? undefined : colour.toUpperCase());
  }

  function typeAccent(text: string) {
    typed = text;
    if (isAccent(text)) set("accent", same(text, base?.accent) ? undefined : text.toUpperCase());
  }

  /** The options of a font menu, the value shown first when another computer set it. */
  const fontMenu = $derived(fontList(themes.catalog?.fonts ?? [], themes.system ?? [], t("appearance.shipped")));
  const fonts = (current: string) => fontOptions(fontMenu, current);

  const FONT_SLOTS = $derived<{ key: "text" | "headings" | "code"; label: string; fallback: string }[]>([
    { key: "text", label: t("appearance.fontText"), fallback: base?.text_font ?? "" },
    { key: "headings", label: t("appearance.fontHeadings"), fallback: base?.headings_font ?? "" },
    { key: "code", label: t("appearance.fontCode"), fallback: base?.code_font ?? "" },
  ]);

  const TOC = $derived<{ value: api.TocShow; label: string }[]>([
    { value: "auto", label: t("appearance.tocAuto") },
    { value: "always", label: t("appearance.yes") },
    { value: "never", label: t("appearance.no") },
  ]);
  const DEPTHS = $derived(
    Array.from({ length: MAX_TOC_DEPTH }, (_, index) => ({
      value: String(index + 1),
      label: plural(index + 1, "appearance.levelsOne", "appearance.levelsOther"),
    })),
  );

  /** What the field of the text `which` holds: nothing while the language takes the default language's. */
  const valueOf = (which: ThemeText) => (inherits(editor.family, shownLang, which) ? "" : textOf(editor.family, shownLang, which));

  /** The title and hint of each text. */
  const TEXTS: Record<ThemeText, { title: MessageKey; hint: MessageKey }> = {
    header: { title: "appearance.header", hint: "appearance.headerHint" },
    footer: { title: "appearance.footer", hint: "appearance.footerHint" },
    notice: { title: "appearance.notice", hint: "appearance.noticeHint" },
    cover_note: { title: "appearance.coverNote", hint: "appearance.coverNoteHint" },
    closing: { title: "appearance.closing", hint: "appearance.closingHint" },
  };

  /** Inserts the token of the field `key` at the end of a text. */
  function insertToken(which: ThemeText, key: string) {
    setText(editor.family, shownLang, which, `${valueOf(which)}{${key}}`);
  }

  /** Asks for a file with one of `extensions`; `null` when the user cancels. */
  const chooseFile = (name: string, extensions: string[]) =>
    open({ multiple: false, directory: false, filters: [{ name, extensions }] });

  const chooseLogo = () =>
    attempt(async () => {
      const file = await chooseFile(t("appearance.logoFilter"), LOGO_EXTENSIONS);
      if (file) await editor.setThemeFile("logo", file);
    });

  const chooseCustom = (slot: "typst" | "css") =>
    attempt(async () => {
      const file = await chooseFile(t(slot === "typst" ? "appearance.typstFilter" : "appearance.cssFilter"), [
        slot === "typst" ? "typ" : "css",
      ]);
      if (file) await editor.setThemeFile(slot, file);
    });

  const exportStarter = () =>
    attempt(async () => {
      if (editor.id === null) return;
      const folder = await open({ directory: true, multiple: false });
      if (!folder) return;
      const written = await api.exportTheme(editor.id, folder);
      showToast({ message: plural(written.length, "appearance.exportedOne", "appearance.exportedOther") });
    });

  const removeTheme = () =>
    attempt(async () => {
      const removing = await confirm({
        title: t("parts.removeThemeTitle"),
        message: `${t("parts.removeThemeText")}\n\n${t("editor.savedAtOnce")}`,
        confirmLabel: t("parts.removeThemeConfirm"),
      });
      if (removing) await editor.removeTheme();
    });

  const custom = $derived(
    [part?.custom?.typst, part?.custom?.css].filter((file): file is string => !!file).map(themeFileName),
  );
</script>

{#snippet about(title: string, hint: string)}
  <div class="about">
    <span class="title">{title}</span>
    {#if hint}<span class="hint">{hint}</span>{/if}
  </div>
{/snippet}

{#snippet tokens(which: ThemeText)}
  {@const prose = PROSE_TEXTS.includes(which)}
  <div class="rule stack">
    <div class="about" id={`theme-${which}`}>
      <span class="title">{t(TEXTS[which].title)}</span>
      <span class="hint">{t(TEXTS[which].hint)}</span>
    </div>
    <div class="tokens">
      {#if prose}
        <textarea
          class="mono"
          rows="2"
          aria-labelledby={`theme-${which}`}
          placeholder={textPlaceholder(editor.family, shownLang, which)}
          value={valueOf(which)}
          oninput={(event) => setText(editor.family, shownLang, which, event.currentTarget.value)}
        ></textarea>
      {:else}
        <input
          class="mono"
          type="text"
          aria-labelledby={`theme-${which}`}
          placeholder={textPlaceholder(editor.family, shownLang, which)}
          value={valueOf(which)}
          oninput={(event) => setText(editor.family, shownLang, which, event.currentTarget.value)}
        />
      {/if}
      <Menu
        heading={t("editor.insertField")}
        items={rows.map((row) => ({
          label: `{${row.key}}`,
          hint: row.label.trim() || fieldLabel(row.key),
          onselect: () => insertToken(which, row.key),
        }))}
        align="right"
      >
        {#snippet trigger()}<span class="add-field"><Icon name="plus" size={13} />{t("editor.field")}</span>{/snippet}
      </Menu>
    </div>
    {#if prose && inherits(editor.family, shownLang, which)}
      <p class="trust">
        <Icon name="warn" size={14} />
        <span>
          {t("appearance.inheritedProse", {
            lang: editor.family.default_lang.toUpperCase(),
            language: languageInText(editor.family.default_lang),
            shown: languageInText(shownLang),
          })}
        </span>
      </p>
    {/if}
  </div>
{/snippet}

<div class="head">
  <h3>{t("appearance.allLanguages")} <span class="hint">{t("appearance.allLanguagesHint")}</span></h3>
</div>

{#if !part}
  <p class="hint">{t("appearance.none")}</p>
{:else}
  <div class="rule stack">
    {@render about(t("appearance.base"), t("appearance.baseHint"))}
    <ThemeGallery selected={part.base ?? DEFAULT_THEME} onselect={(id) => editor.setBase(id)} label={t("appearance.base")} />
  </div>

  <div class="rule">
    {@render about(t("appearance.accent"), t("appearance.accentHint"))}
    <div class="control swatches">
      {#each swatches(base?.accent) as colour (colour)}
        <button
          type="button"
          class="swatch"
          class:on={same(colour, accent)}
          style:background={colour}
          aria-label={colour}
          aria-pressed={same(colour, accent)}
          onclick={() => setAccent(colour)}
        ></button>
      {/each}
      <input
        class="hex mono"
        type="text"
        maxlength="7"
        aria-label={t("appearance.accentHex")}
        aria-invalid={typed !== null && !isAccent(typed)}
        value={typed ?? accent.toUpperCase()}
        oninput={(event) => typeAccent(event.currentTarget.value.trim())}
        onblur={() => (typed = null)}
      />
    </div>
  </div>

  <div class="rule stack">
    {@render about(t("appearance.fonts"), t("appearance.fontsHint"))}
    <div class="fonts">
      {#each FONT_SLOTS as slot (slot.key)}
        {@const current = part.fonts?.[slot.key] ?? slot.fallback}
        <div class="field">
          <span class="caption" id={`font-${slot.key}`}>{slot.label}</span>
          <Select
            options={fonts(current)}
            onopen={loadFonts}
            value={current}
            onchange={(family) => setIn("fonts", slot.key, family, slot.fallback)}
            labelledby={`font-${slot.key}`}
          />
        </div>
      {/each}
    </div>
  </div>

  <div class="rule">
    {@render about(t("appearance.logo"), installed ? t("appearance.logoHint") : t("appearance.saveFirst"))}
    <div class="control logo" class:dragging={drops.dragging && installed}>
      {#if part.logo}
        <span class="logo-file">
          {#if logoFile}
            <img class="logo-picture" {@attach picture(`${imageUrl(logoFile)}?logo=${encodeURIComponent(editor.saved.modified ?? "")}`)} alt={t("appearance.logo")} loading="lazy" decoding="async" />
          {:else}
            <Icon name="file" size={15} />
          {/if}
          <code>{themeFileName(part.logo)}</code>
        </span>
        <Button size="small" disabled={!installed} onclick={chooseLogo}>{t("editor.replace")}</Button>
        <Button size="small" disabled={!installed} onclick={() => attempt(() => editor.setThemeFile("logo", null))}>
          {t("appearance.remove")}
        </Button>
      {:else}
        <span class="drop-hint">{t("appearance.logoDrop")}</span>
        <Button size="small" disabled={!installed} onclick={chooseLogo}>{t("appearance.choose")}</Button>
      {/if}
    </div>
  </div>

  <div class="rule">
    {@render about(t("appearance.cover"), t("appearance.coverHint"))}
    <div class="control">
      <Switch checked={part.cover ?? base?.cover ?? false} onchange={(on) => set("cover", on, base?.cover)}>
        <span class="sr-only">{t("appearance.cover")}</span>
      </Switch>
    </div>
  </div>

  <div class="rule">
    {@render about(t("appearance.toc"), t("appearance.tocHint"))}
    <div class="control">
      <SegmentedControl
        options={TOC}
        value={part.toc?.show ?? base?.toc ?? "auto"}
        onchange={(show) => setIn("toc", "show", show, base?.toc)}
        label={t("appearance.toc")}
      />
      <div class="depth">
        <Select
          options={DEPTHS}
          value={String(part.toc?.depth ?? base?.toc_depth ?? 3)}
          onchange={(depth) => setIn("toc", "depth", Number(depth), base?.toc_depth)}
          disabled={(part.toc?.show ?? base?.toc) === "never"}
        />
      </div>
    </div>
  </div>

  <div class="rule">
    {@render about(t("appearance.numbering"), t("appearance.numberingHint"))}
    <div class="control">
      <Switch checked={part.numbering ?? base?.numbering ?? false} onchange={(on) => set("numbering", on, base?.numbering)}>
        <span class="sr-only">{t("appearance.numbering")}</span>
      </Switch>
    </div>
  </div>

  <div class="rule">
    {@render about(t("appearance.pageSize"), t("appearance.pageSizeHint"))}
    <div class="control">
      <SegmentedControl
        options={[
          { value: "a4", label: "A4" },
          { value: "letter", label: "Letter" },
        ]}
        value={part.page ?? "a4"}
        onchange={(size) => set("page", size, "a4")}
        label={t("appearance.pageSize")}
      />
    </div>
  </div>

  <div class="rule">
    {@render about(t("appearance.web"), t("appearance.webHint"))}
    <div class="control">
      <SegmentedControl
        options={[
          { value: "auto", label: t("appearance.schemeAuto") },
          { value: "light", label: t("appearance.schemeLight") },
          { value: "dark", label: t("appearance.schemeDark") },
        ]}
        value={part.html?.color_scheme ?? "auto"}
        onchange={(scheme) => setIn("html", "color_scheme", scheme, "auto")}
        label={t("appearance.scheme")}
      />
      <SegmentedControl
        options={[
          { value: "embed", label: t("appearance.fontsEmbed") },
          { value: "system", label: t("appearance.fontsSystem") },
        ]}
        value={part.html?.fonts ?? "embed"}
        onchange={(where) => setIn("html", "fonts", where, "embed")}
        label={t("appearance.webFonts")}
      />
    </div>
  </div>

  <div class="rule stack advanced">
    <div class="advanced-head">
      {@render about(
        t("appearance.advanced"),
        t("appearance.advancedHint", { files: custom.length > 0 ? custom.join(", ") : t("appearance.noFile") }),
      )}
      <Button size="small" disabled={!installed} onclick={exportStarter}>{t("appearance.exportStarter")}</Button>
    </div>
    {#each [{ slot: "typst" as const, label: t("appearance.typst"), file: part.custom?.typst }, { slot: "css" as const, label: t("appearance.css"), file: part.custom?.css }] as item (item.slot)}
      <div class="custom">
        <span class="custom-name">{item.label}</span>
        <code>{item.file ? themeFileName(item.file) : t("appearance.noFile")}</code>
        <span class="custom-actions">
          <Button size="small" disabled={!installed} onclick={() => chooseCustom(item.slot)}>
            {item.file ? t("editor.replace") : t("appearance.choose")}
          </Button>
          {#if item.file}
            <Button size="small" disabled={!installed} onclick={() => attempt(() => editor.setThemeFile(item.slot, null))}>
              {t("appearance.remove")}
            </Button>
          {/if}
        </span>
      </div>
    {/each}
    <p class="trust"><Icon name="warn" size={14} /><span>{t("appearance.trust")}</span></p>
  </div>

  <div class="head texts-head" bind:this={textsBlock}>
    <h3>{t("appearance.texts")} <span class="hint">{t("appearance.textsHint")}</span></h3>
    <VariantSwitch {editor} {attempt} />
  </div>
  <p class="hint rule-hint">{t("appearance.textsRule")}</p>
  {#each THEME_TEXTS as which (which)}
    {@render tokens(which)}
  {/each}
  {#if editor.family.variants[shownLang]?.template}
    <div class="rule">
      <Switch
        checked={editor.family.variants[shownLang]?.theme?.pdf === "default"}
        onchange={(on) => setThemePdf(editor.family, shownLang, on)}
        hint={t("appearance.pdfDefaultHint")}
      >
        {t("appearance.pdfDefault")}
      </Switch>
    </div>
  {/if}
  <div class="rule">
    {@render about(t("appearance.wordsHeading"), t("appearance.wordsHint"))}
    <Button size="small" onclick={() => (editor.wordsFor = shownLang)}>{t("card.words")}</Button>
  </div>

  {#if installed && editor.wordLanguages.length > 0}
    <div class="rule">
      {@render about(t("parts.removeThemeHeading"), t("parts.removeThemeHint"))}
      <span title={themeOnly.length > 0 ? t("parts.removeThemeBlocked", { langs: themeOnly.map((lang) => lang.toUpperCase()).join(", ") }) : undefined}>
        <Button size="small" disabled={themeOnly.length > 0} onclick={removeTheme}>{t("parts.removeTheme")}</Button>
      </span>
    </div>
  {/if}
{/if}

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
    padding-bottom: 10px;
    border-bottom: 1px solid var(--rule);
  }

  h3 {
    margin: 0;
    font-size: 14.5px;
    font-weight: 500;
  }

  .hint {
    color: var(--muted);
    font-size: 12px;
    font-weight: 400;
  }

  h3 .hint {
    margin-left: 8px;
  }

  p.hint {
    margin: 0;
  }

  /* A setting: its text, then its control on the right, which goes under the text when
     the row is too narrow for both. A stacked one has its control on a line of its own. */
  .rule {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 11px 0;
    border-bottom: 1px solid var(--rule);
  }

  .rule:last-child {
    border-bottom: 0;
  }

  .rule.stack {
    flex-direction: column;
    align-items: stretch;
  }

  .stack > .about,
  .stack .about {
    flex: none;
  }

  .about {
    display: flex;
    flex: 1 1 14rem;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .title {
    color: var(--head);
    font-size: 13.5px;
  }

  .control {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  .caption {
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .swatches {
    gap: 7px;
  }

  .swatch {
    width: 22px;
    height: 22px;
    padding: 0;
    border: 0;
    border-radius: 50%;
    box-shadow: inset 0 0 0 1px rgb(0 0 0 / 12%);
    cursor: pointer;
  }

  .swatch.on {
    box-shadow:
      0 0 0 2px var(--card),
      0 0 0 4px var(--jade);
  }

  .hex {
    width: 96px;
    min-height: 30px;
    padding: 4px 8px;
    font-size: 12.5px;
  }

  .hex[aria-invalid="true"] {
    border-color: var(--warn);
  }

  .fonts {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px 12px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 5px;
    min-width: 0;
  }

  .logo {
    min-height: 44px;
    padding: 6px 10px;
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 1px var(--fld-edge);
  }

  .logo.dragging {
    box-shadow: inset 0 0 0 1.5px var(--jade);
  }

  .logo-file {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--jade);
  }

  .logo-picture {
    width: 54px;
    height: 32px;
    padding: 2px 4px;
    border-radius: 4px;
    background: #fff;
    box-shadow: inset 0 0 0 1px var(--paper-edge);
    object-fit: contain;
  }

  .logo-file code {
    color: var(--head);
  }

  .drop-hint {
    color: var(--muted);
    font-size: 12px;
  }

  .depth {
    width: 130px;
  }

  /* The second block starts after the last setting of the first, with room above. */
  .texts-head {
    margin-top: 12px;
  }

  .advanced-head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
  }

  /* The rule of the texts, between the block's heading and its first text. */
  .rule-hint {
    padding: 10px 0 0;
  }

  .tokens {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  /* The field button sits on the first line of the field, a textarea included. */
  .tokens :global(.menu-button) {
    align-self: flex-start;
    margin-top: 3px;
  }

  .add-field {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    color: var(--jade);
    font-size: 12.5px;
  }

  .custom {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 12px;
    padding: 6px 0;
    border-top: 1px solid var(--rule);
  }

  .custom-name {
    min-width: 90px;
    color: var(--head);
    font-size: 13px;
  }

  .custom code {
    flex: 1;
    color: var(--muted);
  }

  .custom-actions {
    display: flex;
    gap: 6px;
    margin-left: auto;
  }

  .trust {
    display: flex;
    gap: 6px;
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  .trust :global(svg) {
    flex: none;
    margin-top: 1px;
    color: var(--warn);
  }

  @media (max-width: 1099.98px) {
    h3 .hint {
      display: block;
      margin: 2px 0 0;
    }

    .fonts {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
