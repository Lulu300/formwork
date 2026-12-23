<!-- The Advanced tab of the editor: the settings of a variant that had no screen. Options
     first: how a leading heading, heading numbers, dates, code, thematic breaks, the
     template's sample paragraphs, author lists and the PDF engine are handled. Each row
     says what it does and what applies while it is unset; "Default" removes the key, so
     nothing is written until the user chooses. Then, for a language with a Word template,
     the version table (TPL-07: columns, date format, order, or removal) and the style the
     template gives each role (SPEC section 7). -->
<script lang="ts">
  import type {
    FirstH1,
    HistoryColumn,
    ProfilePdfEngine,
    StyleRole,
    ThematicBreak,
    VariantOptions,
  } from "#lib/api/profile.ts";
  import type { TemplateStyle } from "#lib/api/templates.ts";
  import * as templatesApi from "#lib/api/templates.ts";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { DATE_FORMATS } from "#lib/profiles/formats.ts";
  import Button from "#lib/ui/Button.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import Select, { type SelectOption } from "#lib/ui/Select.svelte";
  import {
    type AdvancedOption,
    CODE_THEMES,
    FIRST_H1S,
    HISTORY_COLUMNS,
    PDF_ENGINES,
    setColumn,
    setOption,
    setStyle,
    setTable,
    STYLE_ROLES,
    styleNames,
    THEMATIC_BREAKS,
  } from "./advanced";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import Rule from "./Rule.svelte";
  import RuleGroup from "./RuleGroup.svelte";
  import SectionHeading from "./SectionHeading.svelte";
  import { dateExamples } from "./shared";
  import SuggestInput from "./SuggestInput.svelte";
  import VariantSwitch from "./VariantSwitch.svelte";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
  }

  let { editor, attempt }: Props = $props();

  /** The width of a list or a text field. */
  const FIELD = "clamp(150px, 40%, 220px)";

  const variant = $derived(editor.variant);
  const lang = $derived(editor.lang);
  /** The variant's table as installed: what "Undo" of a removal brings back. */
  const installedTable = $derived(editor.saved.variants[lang]?.version_table);
  let examples = $state<Record<string, string>>({});

  $effect(() => {
    const current = lang;
    if (!current) return;
    let stale = false;
    void dateExamples(DATE_FORMATS, current).then((written) => !stale && (examples = written));
    return () => (stale = true);
  });

  /** The styles of the variant's template, once read: the mapping picks from them (TPL-15). */
  let templateStyles = $state<TemplateStyle[] | null>(null);

  // Read for an installed profile; a new one has no template to read yet, so it types names.
  $effect(() => {
    const id = editor.id;
    const current = lang;
    void editor.saved;
    templateStyles = null;
    if (id === null || !current || !editor.family.variants[current]?.template) return;
    let stale = false;
    templatesApi.templateStyles(id, current).then(
      (read) => !stale && (templateStyles = read),
      () => undefined,
    );
    return () => (stale = true);
  });

  /** The role names a style that the template, once read, does not have: Formwork makes it (TPL-15). */
  function absent(role: StyleRole): boolean {
    const name = variant?.styles?.[role];
    return Boolean(name && templateStyles && !templateStyles.some((style) => style.name === name));
  }

  const DEFAULT = "default";

  /** The options of a list that starts with "Default" and keeps a value this list does not know, as written. */
  function listed(values: string[], current: string | undefined, label: (value: string) => string): SelectOption[] {
    const known = current !== undefined && !values.includes(current) ? [current] : [];
    return [
      { value: DEFAULT, label: t("advanced.default") },
      ...[...values, ...known].map((value) => ({ value, label: label(value) })),
    ];
  }

  const choose = <K extends AdvancedOption>(key: K, next: string) =>
    variant && setOption(variant, key, (next === DEFAULT ? undefined : next) as VariantOptions[K]);

  const FIRST_H1_LABELS: Record<FirstH1, MessageKey> = {
    title: "advanced.firstH1Title",
    heading: "advanced.firstH1Heading",
    keep: "advanced.firstH1Keep",
  };
  const BREAK_LABELS: Record<ThematicBreak, MessageKey> = {
    rule: "advanced.breakRule",
    hidden: "advanced.breakHidden",
  };
  const ENGINE_LABELS: Record<ProfilePdfEngine, MessageKey> = {
    auto: "advanced.engineAuto",
    word: "advanced.engineWord",
    libreoffice: "advanced.engineLibreoffice",
  };
  const COLUMN_LABELS: Record<HistoryColumn, MessageKey> = {
    version: "advanced.columnVersion",
    date: "advanced.columnDate",
    author: "advanced.columnAuthor",
    changes: "advanced.columnChanges",
  };

  /** The label of a value: its translation, or the value as written when it is not one of ours. */
  const named = (labels: Record<string, MessageKey>) => (value: string) => (value in labels ? t(labels[value]) : value);

  const options = $derived(variant?.options ?? {});
  const FIRST_H1 = $derived(listed(FIRST_H1S, options.first_h1, named(FIRST_H1_LABELS)));
  const THEMATIC = $derived(listed(THEMATIC_BREAKS, options.thematic_break, named(BREAK_LABELS)));
  const ENGINES = $derived(listed(PDF_ENGINES, options.pdf_engine, named(ENGINE_LABELS)));
  const THEMES = $derived(listed(CODE_THEMES, options.code_theme, (value) => value));
  /** The known formats with an example, the variant's own format when it is another. */
  const DATES = $derived(listed(DATE_FORMATS, options.date_format, (value) => examples[value] ?? value));
  const COLUMNS = $derived<SelectOption[]>(HISTORY_COLUMNS.map((key) => ({ value: key, label: t(COLUMN_LABELS[key]) })));
  const DATE_TABLE = $derived(listed(DATE_FORMATS, variant?.version_table?.date_format, (value) => examples[value] ?? value));
  const ORDERS = $derived<{ value: "oldest-first" | "newest-first"; label: string }[]>([
    { value: "oldest-first", label: t("advanced.oldestFirst") },
    { value: "newest-first", label: t("advanced.newestFirst") },
  ]);
  /** A yes or no setting: the default, or a choice made. */
  const YES_NO = $derived([
    { value: DEFAULT, label: t("advanced.default") },
    { value: "yes", label: t("layout.yes") },
    { value: "no", label: t("layout.no") },
  ]);
  const triState = (value: boolean | undefined) => (value === undefined ? DEFAULT : value ? "yes" : "no");
  const fromTriState = (choice: string) => (choice === DEFAULT ? undefined : choice === "yes");
</script>

<SectionHeading title={t("editor.advanced")} hint={t("advanced.intro")}>
  {#if editor.languages.length > 0}<VariantSwitch {editor} {attempt} />{/if}
</SectionHeading>

{#if !variant}
  <p class="hint">{t("editor.templateFirst")}</p>
{:else}
  <div class="rules">
    <RuleGroup title={t("advanced.groupOptions")} hint={t("advanced.groupOptionsHint")} />

    <Rule title={t("advanced.firstH1")} hint={t("advanced.firstH1Hint")} width={FIELD}>
      <Select options={FIRST_H1} value={options.first_h1 ?? DEFAULT} labelledby="adv-first-h1" onchange={(next) => choose("first_h1", next)} />
      <span class="sr-only" id="adv-first-h1">{t("advanced.firstH1")}</span>
    </Rule>

    <Rule title={t("advanced.stripNumbers")} hint={t("advanced.stripNumbersHint")}>
      <SegmentedControl
        options={YES_NO}
        value={triState(options.strip_heading_numbers)}
        label={t("advanced.stripNumbers")}
        onchange={(next) => setOption(variant, "strip_heading_numbers", fromTriState(next))}
      />
    </Rule>

    <Rule title={t("advanced.dateFormat")} hint={t("advanced.dateFormatHint")} width={FIELD}>
      <Select options={DATES} value={options.date_format ?? DEFAULT} labelledby="adv-date" onchange={(next) => choose("date_format", next)} />
      <span class="sr-only" id="adv-date">{t("advanced.dateFormat")}</span>
    </Rule>

    <Rule title={t("advanced.codeTheme")} hint={t("advanced.codeThemeHint")} width={FIELD}>
      <Select options={THEMES} value={options.code_theme ?? DEFAULT} labelledby="adv-code" onchange={(next) => choose("code_theme", next)} />
      <span class="sr-only" id="adv-code">{t("advanced.codeTheme")}</span>
    </Rule>

    <Rule title={t("advanced.thematicBreak")} hint={t("advanced.thematicBreakHint")} width={FIELD}>
      <Select options={THEMATIC} value={options.thematic_break ?? DEFAULT} labelledby="adv-break" onchange={(next) => choose("thematic_break", next)} />
      <span class="sr-only" id="adv-break">{t("advanced.thematicBreak")}</span>
    </Rule>

    <Rule title={t("advanced.fromSamples")} hint={t("advanced.fromSamplesHint")}>
      <SegmentedControl
        options={[
          { value: DEFAULT, label: t("advanced.default") },
          { value: "no", label: t("advanced.off") },
        ]}
        value={options.styles_from_samples === false ? "no" : DEFAULT}
        label={t("advanced.fromSamples")}
        onchange={(next) => setOption(variant, "styles_from_samples", next === DEFAULT ? undefined : false)}
      />
    </Rule>

    <Rule title={t("advanced.authorSeparator")} hint={t("advanced.authorSeparatorHint")} width={FIELD}>
      <input
        type="text"
        class="mono"
        aria-label={t("advanced.authorSeparator")}
        placeholder={t("advanced.authorSeparatorPlaceholder")}
        value={options.author_separator ?? ""}
        oninput={(event) => setOption(variant, "author_separator", event.currentTarget.value)}
      />
    </Rule>

    <Rule title={t("advanced.pdfEngine")} hint={t("advanced.pdfEngineHint")} width={FIELD}>
      <Select options={ENGINES} value={options.pdf_engine ?? DEFAULT} labelledby="adv-engine" onchange={(next) => choose("pdf_engine", next)} />
      <span class="sr-only" id="adv-engine">{t("advanced.pdfEngine")}</span>
    </Rule>

    {#if variant.template}
      <RuleGroup title={t("advanced.groupTable")} hint={t("advanced.groupTableHint")} />
      {#if variant.version_table}
        {@const table = variant.version_table}
        <Rule title={t("advanced.tableHeader")} hint={t("advanced.tableHeaderHint")}>
          <Button size="small" onclick={() => (editor.textsFor = lang)}>{t("card.texts")}</Button>
        </Rule>
        {#each table.columns as column, index (index)}
          <Rule
            title={t("advanced.tableColumn", { number: index + 1 })}
            hint={table.header[index] ?? ""}
            width={FIELD}
            sub
          >
            <Select
              options={COLUMNS}
              value={column}
              labelledby={`adv-column-${index}`}
              onchange={(next) => setColumn(variant, index, next as HistoryColumn)}
            />
            <span class="sr-only" id={`adv-column-${index}`}>{t("advanced.tableColumn", { number: index + 1 })}</span>
          </Rule>
        {/each}
        <Rule title={t("advanced.tableDate")} hint={t("advanced.tableDateHint")} width={FIELD}>
          <Select
            options={DATE_TABLE}
            value={table.date_format ?? DEFAULT}
            labelledby="adv-table-date"
            onchange={(next) => setTable(variant, { date_format: next === DEFAULT ? undefined : next })}
          />
          <span class="sr-only" id="adv-table-date">{t("advanced.tableDate")}</span>
        </Rule>
        <Rule title={t("advanced.tableOrder")} hint={t("advanced.tableOrderHint")}>
          <SegmentedControl
            options={ORDERS}
            value={table.order}
            label={t("advanced.tableOrder")}
            onchange={(next) => setTable(variant, { order: next })}
          />
        </Rule>
        <Rule title={t("advanced.tableRemove")} hint={t("advanced.tableRemoveHint")}>
          <Button size="small" onclick={() => delete variant.version_table}>{t("advanced.tableRemoveButton")}</Button>
        </Rule>
      {:else if installedTable}
        <Rule title={t("advanced.tableNone")} hint={t("advanced.tableRemovedHint")}>
          <Button size="small" onclick={() => (variant.version_table = $state.snapshot(installedTable))}>
            {t("advanced.tableUndo")}
          </Button>
        </Rule>
      {:else}
        <Rule title={t("advanced.tableNone")} hint={t("advanced.tableNoneHint")} />
      {/if}

      <RuleGroup title={t("advanced.groupStyles")} hint={t("advanced.groupStylesHint")} />
      {#each STYLE_ROLES as row (row.role)}
        <Rule
          title={t(`advanced.role.${row.role}`)}
          hint={absent(row.role) ? t("advanced.styleAbsent") : t("advanced.roleDefault", { name: row.fallback })}
          width={FIELD}
        >
          <label class="sr-only" for={`adv-style-${row.role}`}>{t(`advanced.role.${row.role}`)}</label>
          <SuggestInput
            id={`adv-style-${row.role}`}
            placeholder={row.fallback}
            suggestions={templateStyles ? styleNames(templateStyles, row.kind) : []}
            bind:value={() => variant.styles?.[row.role] ?? "", (next) => setStyle(variant, row.role, next)}
          />
        </Rule>
      {/each}
    {/if}
  </div>
{/if}

<style>
  .hint {
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  .rules {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    min-width: 0;
  }
</style>
