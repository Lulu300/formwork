<!-- The Layout tab of the editor (V4-D3): the layout rules of the chosen variant, with a
     switch that turns them all off (`enabled: false`, the 3.0 layout). Each row
     says what the template already does, marks a choice that changes nothing as such
     without disabling it, and the heading page breaks warn when they also reach the cover
     (LAY-02). Rows no template can carry say that "As the template" changes nothing
     (LAY-12). The page numbers group sets the variant's `page_numbers` record, which the
     same switch turns off. Three options follow the rules: the page break after the TOC,
     the TOC fill on open and one proofing language (`align_proofing`, TPL-14).
     "Bake into the template…" writes the rules into the variant's Word template (L5). The
     rules come in groups: tables (with the
     4.7 cell padding and default borders), headings (with the numbering), body text (the
     4.7 indent, justification and line spacing, LAY-17), images (4.7, LAY-13, LAY-14,
     LAY-19) and the document; lengths show and are typed in centimetres. -->
<script lang="ts">
  import LoadFailed from "$lib/ui/LoadFailed.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import type { LayoutReport, PageNumberFormat, PageNumberPosition } from "$lib/api/layout";
  import * as resultsApi from "$lib/api/results";
  import * as templatesApi from "$lib/api/templates";
  import { t, uiLanguage } from "$lib/i18n/current.svelte";
  import { languageInText } from "$lib/profiles.svelte";
  import Button from "$lib/ui/Button.svelte";
  import ChoiceChip from "$lib/ui/ChoiceChip.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import NumberField from "$lib/ui/NumberField.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";
  import Select from "$lib/ui/Select.svelte";
  import Switch from "$lib/ui/Switch.svelte";
  import {
    breaksAfterToc,
    captionSample,
    chips47,
    type Choice,
    cmLength,
    coverReached,
    HEADING_LEVELS,
    LINE_SPACINGS,
    lengthCm,
    OTHER_SPACING,
    prefilledPadding,
    type LayoutRows,
    noEffect,
    pageBreakChip,
    pageNoEffect,
    pageNumberChips,
    type PageNumberRows,
    pageShared,
    formatSample,
    prefilledLevels,
    ruleChip,
    styleName,
    tableChip,
    tocBreakChip,
    tocBreakNoEffect,
    tocChip,
    toLayout,
    toPageNumbers,
    toPageRows,
    toRows,
  } from "./layout";
  import { layoutOptions } from "./layout-options";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import Rule from "./Rule.svelte";
  import RuleGroup from "./RuleGroup.svelte";
  import SectionHeading from "./SectionHeading.svelte";
  import { plural } from "./shared";
  import VariantSwitch from "./VariantSwitch.svelte";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
  }

  let { editor, attempt }: Props = $props();

  /** The widths of a list and of a length field. */
  const LIST = "clamp(150px, 40%, 200px)";
  const LENGTH = "130px";

  /** The language whose rules the bake window is about; `null` while it is closed. */
  let baking = $state<string | null>(null);

  /** What the template of the variant shown already does; `null` until read. */
  let report = $state.raw<LayoutReport | null>(null);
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
    templatesApi
      .templateLayout(id, lang)
      .then((read) => current && (report = read))
      .catch((e) => current && (reportError = resultsApi.commandError(e).message));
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
  const more = $derived(report && chips47(report, language, t));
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

  /** The two side pairs of the cell padding, with their names. */
  const SIDES = [
    ["horizontal", "layout.paddingHorizontal"],
    ["vertical", "layout.paddingVertical"],
  ] as const;
  const paddingSet = $derived(rows.cellPadding.horizontal !== null || rows.cellPadding.vertical !== null);

  /** "Custom" starts from the table style's padding: only the side then changed does something. */
  function setPadding(custom: boolean) {
    update({ cellPadding: custom ? prefilledPadding(report) : { horizontal: null, vertical: null } });
  }

  /** Sets one side pair of the cell padding; an empty field leaves it to the table style. */
  function setPaddingSide(side: "horizontal" | "vertical", cm: number | null) {
    update({ cellPadding: { ...rows.cellPadding, [side]: cm === null ? null : cmLength(cm) } });
  }

  /** "Custom" starts from 1 cm, the usual indent. */
  const setIndent = (custom: boolean) => update({ indent: custom ? "1cm" : null });

  /** The line spacing choice: a listed spacing, "Other" from 1.25, or as the template. */
  const spacingChoice = $derived(
    rows.lineSpacing === null ? "template" : LINE_SPACINGS.includes(rows.lineSpacing) ? String(rows.lineSpacing) : "other",
  );

  function setSpacing(choice: string) {
    update({ lineSpacing: choice === "template" ? null : choice === "other" ? OTHER_SPACING : Number(choice) });
  }

  /** A stored length in centimetres, for its field; `null` when unset. */
  const cm = (length: string | null) => (length === null ? null : lengthCm(length));

  /** A paragraph text short enough for one warning line. */
  const clipped = (text: string) => (text.length > 60 ? `${text.slice(0, 59).trimEnd()}…` : text);

  /** What the selects and switches of the rows offer. */
  const lists = $derived(layoutOptions(editor.lang, rows.imageWidth));
</script>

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

<SectionHeading title={t("editor.layout")} hint={t("layout.intro")}>
  {#if editor.wordLanguages.length > 0}<VariantSwitch {editor} {attempt} languages={editor.wordLanguages} />{/if}
</SectionHeading>

{#if !variant}
  <p class="hint">{t("editor.templateFirst")}</p>
{:else}
  {#if editor.id === null}
    <p class="hint">{t("layout.afterSave")}</p>
  {:else if reportError}
    <p class="hint">{t("layout.reportFailed", { message: reportError })}</p>
  {/if}

  <div class="enabled">
    <Switch checked={rows.enabled} onchange={setEnabled} hint={t("layout.enabledHint")}>
      {t("layout.enabled")}
    </Switch>
    {#if !rows.enabled}<p class="off-note">{t("layout.disabledNote")}</p>{/if}
  </div>

  <!-- Turned off, the rules keep their values for later but cannot change. -->
  <fieldset class="rules" disabled={!rows.enabled}>
    <legend class="sr-only">{t("editor.layout")}</legend>
    <RuleGroup title={t("layout.groupTables")} />
    <Rule title={t("layout.tableWidth")} hint={t("layout.tableWidthHint")} chip={chips?.width}>
      <SegmentedControl
        options={lists.tableWidths}
        value={rows.tableWidth}
        label={t("layout.tableWidth")}
        onchange={(width) => update({ tableWidth: width })}
      />
    </Rule>

    <Rule title={t("layout.splitRows")} hint={t("layout.splitRowsHint")} chip={chips?.split}>
      <SegmentedControl
        options={lists.choices}
        value={rows.splitRows}
        label={t("layout.splitRows")}
        onchange={(choice) => update({ splitRows: choice })}
      />
    </Rule>

    <!-- A table rule: the table style's padding is a hint, never "no effect" (LAY-15). -->
    <Rule title={t("layout.cellPadding")} hint={t("layout.cellPaddingHint")} chip={more?.padding}>
      <SegmentedControl
        options={lists.padding}
        value={paddingSet ? "custom" : "template"}
        label={t("layout.cellPadding")}
        onchange={(choice) => setPadding(choice === "custom")}
      />
      {#snippet extra()}
        {#if paddingSet}
          {#each SIDES as [side, name] (side)}
            <Rule title={t(name)} width={LENGTH} sub>
              <NumberField
                value={cm(rows.cellPadding[side])}
                min={0}
                max={2}
                step={0.05}
                unit="cm"
                optional
                placeholder={t("layout.asTemplate")}
                label={t(name)}
                onchange={(value) => setPaddingSide(side, value)}
              />
            </Rule>
          {/each}
        {/if}
      {/snippet}
    </Rule>

    <Rule title={t("layout.borders")} hint={t("layout.bordersHint")} chip={more?.borders}>
      <SegmentedControl
        options={lists.borders}
        value={rows.borders ?? "template"}
        label={t("layout.borders")}
        onchange={(choice) => update({ borders: choice === "template" ? null : choice })}
      />
      {#snippet extra()}
        {#if rows.borders !== null && report?.table_borders.state === "on"}
          <p class="extra note">{t("layout.bordersIgnored")}</p>
        {/if}
      {/snippet}
    </Rule>

    <Rule title={t("layout.alignNumbers")} hint={t("layout.alignNumbersHint")} chip={more?.alignNumbers}>
      <SegmentedControl
        options={lists.nothingOrOn}
        value={rows.alignNumbers ? "on" : "template"}
        label={t("layout.alignNumbers")}
        onchange={(choice) => update({ alignNumbers: choice === "on" })}
      />
    </Rule>

    <RuleGroup title={t("layout.groupHeadings")} />
    <Rule
      title={t("layout.pageBreaks")}
      hint={t("layout.pageBreaksHint")}
      chip={chips?.breaks}
      idle={noEffect("pageBreaks", rows, report)}
    >
      <SegmentedControl options={lists.choices} value={rows.pageBreaks} label={t("layout.pageBreaks")} onchange={setPageBreaks} />
      {#snippet extra()}
        {#if rows.pageBreaks === "on"}
          {@render levelChips(rows.levels, (level, on) => update({ levels: toggled(rows.levels, level, on) }))}
        {/if}
        {#each cover as paragraph (paragraph)}
          <p class="extra warning">
            <Icon name="warn" size={14} />
            <span>{t("layout.cover", { text: clipped(paragraph.text), style: styleName(paragraph.style, language) })}</span>
          </p>
        {/each}
      {/snippet}
    </Rule>

    <Rule title={t("layout.pageBreaksAfter")} hint={t("layout.pageBreaksAfterHint")} chip={chips?.after}>
      <SegmentedControl
        options={lists.nothingOrOn}
        value={rows.breaksAfter ? "on" : "template"}
        label={t("layout.pageBreaksAfter")}
        onchange={setBreaksAfter}
      />
      {#snippet extra()}
        {#if rows.breaksAfter}
          {@render levelChips(rows.afterLevels, (level, on) =>
            update({ afterLevels: toggled(rows.afterLevels, level, on) }),
          )}
        {/if}
      {/snippet}
    </Rule>

    <Rule
      title={t("layout.keepWithNext")}
      hint={t("layout.keepWithNextHint")}
      chip={chips?.keep}
      idle={noEffect("keepWithNext", rows, report)}
    >
      <SegmentedControl
        options={lists.choices}
        value={rows.keepWithNext}
        label={t("layout.keepWithNext")}
        onchange={(choice) => update({ keepWithNext: choice })}
      />
    </Rule>

    <Rule
      title={t("layout.numbering")}
      hint={t("layout.numberingHint")}
      chip={more?.numbering}
      idle={noEffect("numbering", rows, report)}
    >
      <SegmentedControl
        options={lists.choices}
        value={rows.numbering}
        label={t("layout.numbering")}
        onchange={(choice) => update({ numbering: choice })}
      />
      {#snippet extra()}
        {#if report && rows.numbering === "off" && report.heading_numbering.state === "on"}
          <p class="extra note">{t("layout.numberingOff")}</p>
        {:else if report && rows.numbering === "on" && report.heading_numbering.state !== "on"}
          <p class="extra note">{t("layout.numberingAdded")}</p>
        {/if}
      {/snippet}
    </Rule>

    <RuleGroup title={t("layout.groupBody")} hint={t("layout.groupBodyHint")} />
    <Rule
      title={t("layout.indent")}
      hint={t("layout.indentHint")}
      chip={more?.indent}
      idle={noEffect("indent", rows, report)}
    >
      <SegmentedControl
        options={lists.custom}
        value={rows.indent === null ? "template" : "custom"}
        label={t("layout.indent")}
        onchange={(choice) => setIndent(choice === "custom")}
      />
      {#snippet extra()}
        {#if rows.indent !== null}
          <Rule title={t("layout.indentLength")} width={LENGTH} sub>
            <NumberField
              value={cm(rows.indent)}
              min={0}
              max={5}
              step={0.05}
              unit="cm"
              label={t("layout.indentLength")}
              onchange={(value) => value !== null && update({ indent: cmLength(value) })}
            />
          </Rule>
        {/if}
      {/snippet}
    </Rule>

    <Rule
      title={t("layout.justify")}
      hint={t("layout.justifyHint")}
      chip={more?.justify}
      idle={noEffect("justify", rows, report)}
    >
      <SegmentedControl
        options={lists.choices}
        value={rows.justify}
        label={t("layout.justify")}
        onchange={(choice) => update({ justify: choice })}
      />
    </Rule>

    <Rule
      title={t("layout.lineSpacing")}
      hint={t("layout.lineSpacingHint")}
      chip={more?.lineSpacing}
      idle={noEffect("lineSpacing", rows, report)}
    >
      <SegmentedControl options={lists.spacings} value={spacingChoice} label={t("layout.lineSpacing")} onchange={setSpacing} />
      {#snippet extra()}
        {#if spacingChoice === "other"}
          <Rule title={t("layout.spacingValue")} width={LENGTH} sub>
            <NumberField
              value={rows.lineSpacing}
              min={1}
              max={3}
              step={0.05}
              label={t("layout.spacingValue")}
              onchange={(value) => value !== null && update({ lineSpacing: value })}
            />
          </Rule>
        {/if}
      {/snippet}
    </Rule>

    <Rule
      title={t("layout.widowControl")}
      hint={t("layout.widowControlHint")}
      chip={chips?.widows}
      idle={noEffect("widowControl", rows, report)}
    >
      <SegmentedControl
        options={lists.choices}
        value={rows.widowControl}
        label={t("layout.widowControl")}
        onchange={(choice) => update({ widowControl: choice })}
      />
    </Rule>

    <Rule title={t("layout.keepWithIntro")} hint={t("layout.keepWithIntroHint")} chip={more?.keepWithIntro}>
      <SegmentedControl
        options={lists.nothingOrOn}
        value={rows.keepWithIntro ? "on" : "template"}
        label={t("layout.keepWithIntro")}
        onchange={(choice) => update({ keepWithIntro: choice === "on" })}
      />
    </Rule>

    <RuleGroup title={t("layout.groupImages")} hint={t("layout.groupImagesHint")} />
    <Rule
      title={t("layout.imageWidth")}
      hint={t("layout.imageWidthHint")}
      chip={more?.imageWidth}
      idle={noEffect("imageWidth", rows, report)}
      width={LIST}
    >
      <Select
        options={lists.imageWidths}
        value={rows.imageWidth === null ? "template" : String(rows.imageWidth)}
        labelledby="layout-image-width"
        onchange={(next) => update({ imageWidth: next === "template" ? null : Number(next) })}
      />
      <span class="sr-only" id="layout-image-width">{t("layout.imageWidth")}</span>
    </Rule>

    <Rule
      title={t("layout.imageAlign")}
      hint={t("layout.imageAlignHint")}
      chip={more?.imageAlign}
      idle={noEffect("imageAlign", rows, report)}
    >
      <SegmentedControl
        options={lists.imageAligns}
        value={rows.imageAlign ?? "template"}
        label={t("layout.imageAlign")}
        onchange={(choice) => update({ imageAlign: choice === "template" ? null : choice })}
      />
    </Rule>

    <Rule title={t("layout.captions")} hint={t("layout.captionsHint")} chip={more?.captions}>
      <SegmentedControl
        options={lists.nothingOrOn}
        value={rows.captions ? "on" : "template"}
        label={t("layout.captions")}
        onchange={(choice) => update({ captions: choice === "on" })}
      />
      {#snippet extra()}
        {#if rows.captions}
          <p class="extra note">{t("layout.captionsSample", { text: captionSample(editor.lang) })}</p>
          {#if report && !report.caption_style}<p class="extra note">{t("layout.captionStyle")}</p>{/if}
        {/if}
      {/snippet}
    </Rule>

    <RuleGroup title={t("layout.groupDocument")} />
    <Rule
      title={t("layout.tocLevels")}
      hint={t("layout.tocLevelsHint")}
      chip={chips?.toc}
      idle={noEffect("tocLevels", rows, report)}
      width={LIST}
    >
      <Select
        options={lists.tocLevels}
        value={rows.tocLevels === null ? "template" : String(rows.tocLevels)}
        labelledby="layout-toc-levels"
        onchange={(next) => update({ tocLevels: next === "template" ? null : Number(next) })}
      />
      <span class="sr-only" id="layout-toc-levels">{t("layout.tocLevels")}</span>
    </Rule>

    <Rule
      title={t("layout.pageNumbers")}
      hint={t("layout.pageNumbersHint")}
      chip={pageChips?.enabled}
      idle={pageNoEffect("enabled", pageRows, rows.enabled, report)}
    >
      <SegmentedControl
        options={lists.choices}
        value={pageRows.enabled}
        label={t("layout.pageNumbers")}
        onchange={(choice) => updatePages({ enabled: choice })}
      />
      {#snippet extra()}
        {#if pageRows.enabled !== "off"}
          <Rule
            title={t("layout.pageFormat")}
            chip={pageChips?.format}
            idle={pageNoEffect("format", pageRows, rows.enabled, report)}
            width={LIST}
            sub
          >
            <Select
              options={lists.pageFormats}
              value={pageRows.format ?? "template"}
              labelledby="layout-page-format"
              onchange={(next) => updatePages({ format: next === "template" ? null : (next as PageNumberFormat) })}
            />
            <span class="sr-only" id="layout-page-format">{t("layout.pageFormat")}</span>
          </Rule>
          <Rule
            title={t("layout.pagePosition")}
            chip={pageChips?.position}
            idle={pageNoEffect("position", pageRows, rows.enabled, report)}
            width={LIST}
            sub
          >
            <Select
              options={lists.pagePositions}
              value={pageRows.position ?? "template"}
              labelledby="layout-page-position"
              onchange={(next) => updatePages({ position: next === "template" ? null : (next as PageNumberPosition) })}
            />
            <span class="sr-only" id="layout-page-position">{t("layout.pagePosition")}</span>
          </Rule>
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
      {/snippet}
    </Rule>
  </fieldset>

  <!-- An option, not a layout rule: it applies whether the rules are on or off. -->
  <Rule
    title={t("layout.tocBreak")}
    hint={t("layout.tocBreakHint")}
    chip={chips?.tocBreak}
    idle={tocBreakNoEffect(tocBreak, report)}
  >
    <SegmentedControl
      options={lists.tocBreaks}
      value={tocBreak ? "template" : "off"}
      label={t("layout.tocBreak")}
      onchange={(choice) => editor.setTocBreak(editor.lang, choice === "template")}
    />
  </Rule>

  <Rule title={t("layout.tocUpdate")} hint={t("layout.tocUpdateHint")}>
    <SegmentedControl
      options={lists.nothingOrOn}
      value={variant.options.toc_update_on_open ? "on" : "template"}
      label={t("layout.tocUpdate")}
      onchange={(choice) => editor.setTocUpdate(editor.lang, choice === "on")}
    />
  </Rule>

  <!-- Not a layout rule either: the language Word checks each style of the template in (TPL-14). -->
  <Rule title={t("layout.proofing")} hint={t("layout.proofingHint", { language: languageInText(editor.lang) })}>
    <SegmentedControl
      options={lists.nothingOrOn}
      value={variant.align_proofing ? "on" : "template"}
      label={t("layout.proofing")}
      onchange={(choice) => editor.setAlignProofing(editor.lang, choice === "on")}
    />
  </Rule>

  {#if editor.id !== null && variant.template}
    <div class="bake">
      <span class="hint">{t("bake.openHint")}</span>
      <Button size="small" onclick={() => (baking = editor.lang)}>{t("bake.open")}</Button>
    </div>
  {/if}
{/if}

{#if baking !== null}
  {#await import("./BakeDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: BakeDialog }}
    <BakeDialog {editor} lang={baking} {report} {attempt} onclose={() => (baking = null)} />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

<style>
  .hint,
  .off-note,
  .note {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  .enabled {
    padding: 11px 0;
    border-bottom: 1px solid var(--rule);
  }

  .off-note {
    margin-top: 8px;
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

  .extra {
    flex-basis: 100%;
  }

  .bake {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 16px;
    padding: 11px 0;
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

  /* Very large windows: two columns of rules. */
  @media (min-width: 1800px) {
    .rules {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
