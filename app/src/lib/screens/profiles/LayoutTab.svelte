<!-- The Layout tab of the editor (V4-D3): the layout rules of the chosen variant, with a
     switch that turns them all off (`enabled: false`, the 3.0 layout). Each row
     says what the template already does, marks a choice that changes nothing as such
     without disabling it, and the heading page breaks warn when they also reach the cover
     (LAY-02). The page break after headings has no template state: no style can do it
     (LAY-12). The page numbers group sets the variant's `page_numbers` record, which the
     same switch turns off. Two options follow the rules: the page break after the TOC and
     one proofing language (`align_proofing`, TPL-14). "Bake into the template…" writes the
     rules into the variant's Word template (L5). -->
<script lang="ts">
  import * as api from "$lib/api";
  import { t, uiLanguage } from "$lib/i18n/current.svelte";
  import { languageInText } from "$lib/profiles.svelte";
  import Badge from "$lib/ui/Badge.svelte";
  import Button from "$lib/ui/Button.svelte";
  import ChoiceChip from "$lib/ui/ChoiceChip.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";
  import Select, { type SelectOption } from "$lib/ui/Select.svelte";
  import Switch from "$lib/ui/Switch.svelte";
  import {
    breaksAfterToc,
    type Chip,
    type Choice,
    coverReached,
    HEADING_LEVELS,
    type LayoutRows,
    noEffect,
    PAGE_FORMATS,
    PAGE_POSITIONS,
    pageBreakChip,
    pageNoEffect,
    pageNumberChips,
    type PageNumberRows,
    pageShared,
    positionText,
    formatSample,
    prefilledLevels,
    ruleChip,
    styleName,
    tableChip,
    TOC_LEVELS,
    tocBreakChip,
    tocBreakNoEffect,
    tocChip,
    toLayout,
    toPageNumbers,
    toPageRows,
    toRows,
  } from "./layout";
  import BakeDialog from "./BakeDialog.svelte";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import { plural } from "./shared";
  import VariantSwitch from "./VariantSwitch.svelte";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
  }

  let { editor, attempt }: Props = $props();

  /** The language whose rules the bake window is about; `null` while it is closed. */
  let baking = $state<string | null>(null);

  /** What the template of the variant shown already does; `null` until read. */
  let report = $state<api.LayoutReport | null>(null);
  let reportError = $state<string | null>(null);

  const variant = $derived(editor.variant);
  const rows = $derived(toRows(variant?.layout));
  const pageRows = $derived(toPageRows(variant?.page_numbers));
  const language = $derived(uiLanguage());
  const tocBreak = $derived(variant ? breaksAfterToc(variant.options) : true);

  // The tab is about the Word part: a language with the theme only gives way to the first
  // one with a Word template.
  $effect(() => {
    const word = editor.wordLanguages;
    if (word.length > 0 && !word.includes(editor.lang)) editor.lang = word[0];
  });

  // The report of the installed variant, read again after each save or template change.
  $effect(() => {
    const id = editor.id;
    const lang = editor.lang;
    void editor.saved.modified;
    report = null;
    reportError = null;
    if (id === null || !lang) return;
    let current = true;
    api
      .templateLayout(id, lang)
      .then((read) => current && (report = read))
      .catch((e) => current && (reportError = api.commandError(e).message));
    return () => {
      current = false;
    };
  });

  const chips = $derived(
    report && {
      width: tableChip("width", report, t),
      split: tableChip("split", report, t),
      breaks: pageBreakChip(report, language, t),
      after: { text: t("layout.pageBreaksAfterChip"), on: false },
      keep: ruleChip(report.keep_with_next, language, t),
      widows: ruleChip(report.widow_control, language, t),
      toc: tocChip(report, t, (count) => plural(count, "layout.tocOne", "layout.tocOther")),
      tocBreak: tocBreakChip(report, language, t),
    },
  );
  const cover = $derived(coverReached(rows, report));
  const pageChips = $derived(report && pageNumberChips(report, language, t));

  /** Sets some rows of the variant's layout; a layout that sets nothing is removed. */
  function update(change: Partial<LayoutRows>) {
    if (!variant) return;
    const layout = toLayout({ ...rows, ...change });
    if (layout) variant.layout = layout;
    else delete variant.layout;
  }

  /** Sets some settings of the variant's page numbers; a record that sets nothing is removed. */
  function updatePages(change: Partial<PageNumberRows>) {
    if (!variant) return;
    const numbers = toPageNumbers({ ...pageRows, ...change });
    if (numbers) variant.page_numbers = numbers;
    else delete variant.page_numbers;
  }

  /**
   * Turns the rules on or off. Turned off, a bake waiting for Save is dropped first, so the
   * rules it took out come back to the variant (L5).
   */
  function setEnabled(on: boolean) {
    if (!on) editor.dropBake(editor.lang, "bake.droppedRulesOff");
    update({ enabled: on });
  }

  /** "Yes" starts from the levels the template already breaks before. */
  function setPageBreaks(choice: Choice) {
    update({ pageBreaks: choice, levels: choice === "on" ? prefilledLevels(report) : [] });
  }

  /** `levels` with `level` added or taken out. */
  const toggled = (levels: number[], level: number, on: boolean) =>
    on ? [...levels, level] : levels.filter((other) => other !== level);

  /** "Yes" starts from level 1, the usual wish (a chapter title page). */
  function setBreaksAfter(choice: Choice) {
    update({ breaksAfter: choice === "on", afterLevels: choice === "on" ? [1] : [] });
  }

  function setTocBreak(on: boolean) {
    if (!variant) return;
    if (on) delete variant.options.page_break_after_toc;
    else variant.options.page_break_after_toc = false;
  }

  /** A paragraph text short enough for one warning line. */
  const clipped = (text: string) => (text.length > 60 ? `${text.slice(0, 59).trimEnd()}…` : text);

  const CHOICES = $derived<{ value: Choice; label: string }[]>([
    { value: "template", label: t("layout.asTemplate") },
    { value: "on", label: t("layout.yes") },
    { value: "off", label: t("layout.no") },
  ]);
  /** No template can break after a heading, so "No" is "as the template". */
  const AFTER_CHOICES = $derived<{ value: Choice; label: string }[]>([
    { value: "off", label: t("layout.no") },
    { value: "on", label: t("layout.yes") },
  ]);
  const WIDTHS = $derived<{ value: api.TableWidth; label: string }[]>([
    { value: "content", label: t("layout.widthContent") },
    { value: "page", label: t("layout.widthPage") },
  ]);
  const FORMATS = $derived<SelectOption[]>([
    { value: "template", label: t("layout.asTemplate") },
    ...PAGE_FORMATS.map((format) => ({ value: format, label: formatSample(format, editor.lang) })),
  ]);
  const POSITIONS = $derived<SelectOption[]>([
    { value: "template", label: t("layout.asTemplate") },
    ...PAGE_POSITIONS.map((position) => ({ value: position, label: positionText(position, t) })),
  ]);
  const TOC = $derived<SelectOption[]>([
    { value: "template", label: t("layout.asTemplate") },
    ...TOC_LEVELS.map((count) => ({
      value: String(count),
      label: count === 1 ? t("layout.tocLevel1") : t("layout.tocLevelsTo", { count }),
    })),
  ]);
</script>

{#snippet about(title: string, hint: string, chip: Chip | null | undefined, idle: boolean)}
  <div class="about">
    <span class="title">{title}</span>
    <span class="hint">{hint}</span>
    {#if chip || idle}
      <span class="marks">
        {#if chip}<span class="chip" class:on={chip.on} title={chip.text}>{chip.text}</span>{/if}
        {#if idle}<span class="idle" title={t("layout.noEffectHint")}><Badge>{t("layout.noEffect")}</Badge></span>{/if}
      </span>
    {/if}
  </div>
{/snippet}

{#snippet levelChips(levels: number[], set: (level: number, on: boolean) => void)}
  <div class="extra levels" role="group" aria-label={t("layout.levels")}>
    <span class="caption">{t("layout.levels")}</span>
    {#each HEADING_LEVELS as level (level)}
      <!-- The last level checked stays: "No" is the way to none. -->
      <ChoiceChip
        checked={levels.includes(level)}
        disabled={levels.length === 1 && levels.includes(level)}
        onchange={(on) => set(level, on)}
      >
        <span class="sr-only">{t("layout.level", { level })}</span><span aria-hidden="true">{level}</span>
      </ChoiceChip>
    {/each}
  </div>
{/snippet}

<div class="head">
  <h3>{t("editor.layout")} <span class="hint">{t("layout.intro")}</span></h3>
  {#if editor.wordLanguages.length > 0}<VariantSwitch {editor} {attempt} languages={editor.wordLanguages} />{/if}
</div>

{#if !variant}
  <p class="hint">{t("editor.templateFirst")}</p>
{:else}
  {#if editor.id === null}
    <p class="hint">{t("layout.afterSave")}</p>
  {:else if reportError}
    <p class="hint">{t("layout.reportFailed", { message: reportError })}</p>
  {/if}

  <div class="rule enabled">
    <Switch checked={rows.enabled} onchange={setEnabled} hint={t("layout.enabledHint")}>
      {t("layout.enabled")}
    </Switch>
    {#if !rows.enabled}<p class="extra off-note">{t("layout.disabledNote")}</p>{/if}
  </div>

  <!-- Turned off, the rules keep their values for later but cannot change. -->
  <fieldset class="rules" disabled={!rows.enabled}>
    <legend class="sr-only">{t("editor.layout")}</legend>
    <div class="rule">
      {@render about(t("layout.tableWidth"), t("layout.tableWidthHint"), chips?.width, false)}
      <div class="control">
        <SegmentedControl
          options={WIDTHS}
          value={rows.tableWidth}
          label={t("layout.tableWidth")}
          onchange={(width) => update({ tableWidth: width })}
        />
      </div>
    </div>

    <div class="rule">
      {@render about(t("layout.splitRows"), t("layout.splitRowsHint"), chips?.split, false)}
      <div class="control">
        <SegmentedControl
          options={CHOICES}
          value={rows.splitRows}
          label={t("layout.splitRows")}
          onchange={(choice) => update({ splitRows: choice })}
        />
      </div>
    </div>

    <div class="rule">
      {@render about(t("layout.pageBreaks"), t("layout.pageBreaksHint"), chips?.breaks, noEffect("pageBreaks", rows, report))}
      <div class="control">
        <SegmentedControl options={CHOICES} value={rows.pageBreaks} label={t("layout.pageBreaks")} onchange={setPageBreaks} />
      </div>
      {#if rows.pageBreaks === "on"}
        {@render levelChips(rows.levels, (level, on) => update({ levels: toggled(rows.levels, level, on) }))}
      {/if}
      {#each cover as paragraph (paragraph)}
        <p class="extra warning">
          <Icon name="warn" size={14} />
          <span>{t("layout.cover", { text: clipped(paragraph.text), style: styleName(paragraph.style, language) })}</span>
        </p>
      {/each}
    </div>

    <div class="rule">
      {@render about(t("layout.pageBreaksAfter"), t("layout.pageBreaksAfterHint"), chips?.after, false)}
      <div class="control">
        <SegmentedControl
          options={AFTER_CHOICES}
          value={rows.breaksAfter ? "on" : "off"}
          label={t("layout.pageBreaksAfter")}
          onchange={setBreaksAfter}
        />
      </div>
      {#if rows.breaksAfter}
        {@render levelChips(rows.afterLevels, (level, on) =>
          update({ afterLevels: toggled(rows.afterLevels, level, on) }),
        )}
      {/if}
    </div>

    <div class="rule">
      {@render about(t("layout.keepWithNext"), t("layout.keepWithNextHint"), chips?.keep, noEffect("keepWithNext", rows, report))}
      <div class="control">
        <SegmentedControl
          options={CHOICES}
          value={rows.keepWithNext}
          label={t("layout.keepWithNext")}
          onchange={(choice) => update({ keepWithNext: choice })}
        />
      </div>
    </div>

    <div class="rule">
      {@render about(t("layout.widowControl"), t("layout.widowControlHint"), chips?.widows, noEffect("widowControl", rows, report))}
      <div class="control">
        <SegmentedControl
          options={CHOICES}
          value={rows.widowControl}
          label={t("layout.widowControl")}
          onchange={(choice) => update({ widowControl: choice })}
        />
      </div>
    </div>

    <div class="rule">
      {@render about(t("layout.tocLevels"), t("layout.tocLevelsHint"), chips?.toc, noEffect("tocLevels", rows, report))}
      <div class="control select">
        <Select
          options={TOC}
          value={rows.tocLevels === null ? "template" : String(rows.tocLevels)}
          labelledby="layout-toc-levels"
          onchange={(next) => update({ tocLevels: next === "template" ? null : Number(next) })}
        />
        <span class="sr-only" id="layout-toc-levels">{t("layout.tocLevels")}</span>
      </div>
    </div>

    <div class="rule">
      {@render about(t("layout.pageNumbers"), t("layout.pageNumbersHint"), pageChips?.enabled, pageNoEffect("enabled", pageRows, rows.enabled, report))}
      <div class="control">
        <SegmentedControl
          options={CHOICES}
          value={pageRows.enabled}
          label={t("layout.pageNumbers")}
          onchange={(choice) => updatePages({ enabled: choice })}
        />
      </div>
      {#if pageRows.enabled !== "off"}
        <div class="extra sub">
          {@render about(t("layout.pageFormat"), "", pageChips?.format, pageNoEffect("format", pageRows, rows.enabled, report))}
          <div class="control select">
            <Select
              options={FORMATS}
              value={pageRows.format ?? "template"}
              labelledby="layout-page-format"
              onchange={(next) => updatePages({ format: next === "template" ? null : (next as api.PageNumberFormat) })}
            />
            <span class="sr-only" id="layout-page-format">{t("layout.pageFormat")}</span>
          </div>
        </div>
        <div class="extra sub">
          {@render about(t("layout.pagePosition"), "", pageChips?.position, pageNoEffect("position", pageRows, rows.enabled, report))}
          <div class="control select">
            <Select
              options={POSITIONS}
              value={pageRows.position ?? "template"}
              labelledby="layout-page-position"
              onchange={(next) => updatePages({ position: next === "template" ? null : (next as api.PageNumberPosition) })}
            />
            <span class="sr-only" id="layout-page-position">{t("layout.pagePosition")}</span>
          </div>
        </div>
      {/if}
      {#if report?.page_numbers && pageShared(report)}
        <p class="extra warning">
          <Icon name="warn" size={14} />
          <span>{t("layout.pageShared", { text: clipped(report.page_numbers.text) })}</span>
        </p>
      {:else if report?.page_numbers?.format === "custom"}
        <p class="extra note">{t("layout.pageCustom", { text: clipped(report.page_numbers.text) })}</p>
      {:else if report && !report.page_numbers && pageRows.enabled === "on"}
        <p class="extra note">
          {t("layout.pageAdded", { text: formatSample(pageRows.format ?? "page_of_total", editor.lang) })}
        </p>
      {/if}
    </div>
  </fieldset>

  <!-- An option, not a layout rule: it applies whether the rules are on or off. -->
  <div class="rule">
    {@render about(t("layout.tocBreak"), t("layout.tocBreakHint"), chips?.tocBreak, tocBreakNoEffect(tocBreak, report))}
    <div class="control">
      <Switch checked={tocBreak} onchange={setTocBreak}><span class="sr-only">{t("layout.tocBreak")}</span></Switch>
    </div>
  </div>

  <!-- Not a layout rule either: the language Word checks each style of the template in (TPL-14). -->
  <div class="rule">
    {@render about(t("layout.proofing"), t("layout.proofingHint", { language: languageInText(editor.lang) }), null, false)}
    <div class="control">
      <Switch checked={!!variant.align_proofing} onchange={(on) => editor.setAlignProofing(editor.lang, on)}>
        <span class="sr-only">{t("layout.proofing")}</span>
      </Switch>
    </div>
  </div>

  {#if editor.id !== null && variant.template}
    <div class="rule bake">
      <span class="hint">{t("bake.openHint")}</span>
      <Button size="small" onclick={() => (baking = editor.lang)}>{t("bake.open")}</Button>
    </div>
  {/if}
{/if}

{#if baking !== null}
  <BakeDialog {editor} lang={baking} {report} {attempt} onclose={() => (baking = null)} />
{/if}

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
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

  .rules {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 0 32px;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  .rules:disabled {
    opacity: 0.55;
  }

  .rule > :global(.switch-row) {
    flex: 1 1 100%;
  }

  .off-note {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  /* A rule: its text and chip, then its control on the right, which goes under the text
     when the row is too narrow for both. Levels and warnings take a line of their own. */
  .rule {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 11px 0;
    border-bottom: 1px solid var(--rule);
  }

  .about {
    display: flex;
    flex: 1 1 16rem;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .title {
    color: var(--head);
    font-size: 13.5px;
  }

  .marks {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px 8px;
    margin-top: 3px;
  }

  /* What the template does: up to two lines, the whole text in the tooltip. */
  .chip {
    display: -webkit-box;
    max-width: 100%;
    padding: 2px 8px;
    overflow: hidden;
    border-radius: 10px;
    background: var(--fill);
    box-shadow: inset 0 0 0 1px var(--rule);
    color: var(--muted);
    font-size: 11.5px;
    line-height: 1.35;
    overflow-wrap: anywhere;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 2;
    line-clamp: 2;
  }

  .chip.on {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--title);
  }

  .idle {
    display: inline-flex;
  }

  .control {
    flex: none;
    max-width: 100%;
  }

  .control.select {
    width: clamp(150px, 40%, 200px);
  }

  .extra {
    flex-basis: 100%;
  }

  /* A setting of a group: its text and control on a line of their own, indented. */
  .sub {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding-left: 16px;
  }

  .note {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  .levels {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  .caption {
    margin-right: 4px;
    color: var(--muted);
    font-size: 12.5px;
  }

  .warning {
    display: flex;
    align-items: flex-start;
    gap: 6px;
    margin: 0;
    padding: 5px 9px;
    border-radius: var(--radius);
    background: var(--warn-soft);
    color: var(--head);
    font-size: 12px;
    overflow-wrap: anywhere;
  }

  .warning :global(svg) {
    margin-top: 1px;
    color: var(--warn);
  }

  .bake {
    border-bottom: 0;
  }

  /* Very large windows: two columns of rules. */
  @media (min-width: 1800px) {
    .rules {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
