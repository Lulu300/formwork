<!-- The Typography tab of the editor (05-03, D15): the rules of the chosen variant, each
     with the choices the engine supports and the language default shown as such. The
     sample sentence stays in view and shows the engine's result for the current rules.
     The last rows turn the variant's formulas (`math`, MTH-01) and Mermaid diagrams
     (`mermaid`, MER-01) on or off: like the rules, they change how the body text is
     written, per language. With a theme, a Word | Thème control beside Variante links the
     language's theme rules to Word's (the default: one set for both) or unlinks them: the
     theme gets a copy it then edits, each rule that differs naming the other part's value,
     and relinking asks first (4.2). -->
<script lang="ts">
  import LoadFailed from "$lib/ui/LoadFailed.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import * as api from "$lib/api";
  import type { MessageKey } from "$lib/i18n";
  import { t } from "$lib/i18n/current.svelte";
  import { DATE_FORMATS, fromLdml, isOn, setOn } from "$lib/profiles";
  import { languageInText } from "$lib/profiles.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import SegmentedControl from "$lib/ui/SegmentedControl.svelte";
  import Select, { type SelectOption } from "$lib/ui/Select.svelte";
  import Switch from "$lib/ui/Switch.svelte";
  import type { PreviewPart } from "./preview-state";
  import type { ProfileEditor } from "./profile-editor.svelte";
  import { dateExamples } from "./shared";
  import {
    relinkTypography,
    type TypographyRule as Rule,
    typographyDifferences,
    typographyLinked,
    unlinkTypography,
    withTypographyEnabled,
  } from "./theme";
  import VariantSwitch from "./VariantSwitch.svelte";

  interface Props {
    editor: ProfileEditor;
    attempt: (action: () => Promise<unknown>) => Promise<void>;
    /** The rules edited while the language's Word and theme rules are unlinked. */
    part: PreviewPart;
  }

  let { editor, attempt, part = $bindable() }: Props = $props();

  type Rules = Required<Omit<api.Typography, "enabled">>;

  /** The sample sentence of each language, as typed: straight quotes, three dots, digits. */
  const SAMPLES: Record<string, string> = {
    fr: `"Bonjour" ! Voici l'exemple : 1234,56 €, le 2026-11-12 — à bientôt...`,
    en: `"Hello"! Here's the example: 1234.56 €, on 2026-11-12 — see you...`,
    de: `"Hallo"! Hier ist das Beispiel: 1234,56 €, am 2026-11-12 — bis bald...`,
  };

  let defaults = $state<Rules | null>(null);
  let sample = $state("");
  let examples = $state<Record<string, string>>({});

  const lang = $derived(editor.lang);
  const variant = $derived(editor.variant);
  const linked = $derived(typographyLinked(variant));
  /** The theme's own rules are edited: unlinked, with Thème selected. */
  const editsTheme = $derived(editor.hasTheme && !linked && part === "theme");
  const typography = $derived((editsTheme ? variant?.theme?.typography : variant?.typography) ?? {});
  /** The value of each rule in the other part, by rule, where the two differ. */
  const others = $derived(
    new Map(
      typographyDifferences(variant, defaults).map((difference) => [
        difference.rule,
        editsTheme ? difference.word : difference.theme,
      ]),
    ),
  );
  /** The relink question is open. */
  let relinking = $state(false);
  const text = $derived(SAMPLES[lang] ?? SAMPLES.en);
  const enabled = $derived(typography.enabled !== false);

  $effect(() => {
    const current = lang;
    if (!current) return;
    let stale = false;
    api
      .typographyDefaults(current)
      .then((read) => !stale && (defaults = read))
      .catch(() => !stale && (defaults = null));
    void dateExamples(DATE_FORMATS, current).then((written) => !stale && (examples = written));
    return () => (stale = true);
  });

  // The sample as the engine writes it with the rules shown.
  $effect(() => {
    const rules = $state.snapshot(typography);
    const current = lang;
    if (!current) return;
    let stale = false;
    const timer = setTimeout(() => {
      api
        .typesetSample(rules, current, text)
        .then((written) => !stale && (sample = written.value))
        .catch(() => !stale && (sample = text));
    }, 120);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  });

  /** The value a rule has: the variant's, else the language default. */
  function value<R extends Rule>(rule: R): Rules[R] | undefined {
    return (typography[rule] as Rules[R] | undefined) ?? defaults?.[rule];
  }

  /** Gives the rules edited, Word's or the theme's own, the record `rules`. */
  function write(rules: api.Typography) {
    if (!variant) return;
    if (editsTheme) variant.theme = { ...variant.theme, typography: rules };
    else variant.typography = rules;
  }

  /** `false` skips every rule of the rules edited; on removes the key, the default, and keeps the rules. */
  function setEnabled(on: boolean) {
    write(withTypographyEnabled(typography, on));
  }

  /** Sets a rule of the rules edited. */
  function set<R extends Rule>(rule: R, next: Rules[R]) {
    write({ ...typography, [rule]: next });
  }

  /** Lets a rule follow the language again. */
  function reset(rule: Rule) {
    const { [rule]: _dropped, ...rest } = typography;
    write(rest);
  }

  /** Gives the theme its own copy of the Word rules, then shows them. */
  function unlink() {
    if (!variant) return;
    unlinkTypography(variant);
    part = "theme";
  }

  /** The theme follows the Word rules again; its own go. */
  function relink() {
    if (!variant) return;
    relinkTypography(variant);
    part = "word";
  }

  /** A rule's value as its list or switch shows it. */
  function valueLabel(rule: Rule, shown: unknown): string {
    if (typeof shown === "boolean") return t(shown ? "typography.on" : "typography.off");
    const lists: Partial<Record<Rule, SelectOption[]>> = {
      space_before: SPACE,
      quotes: QUOTES,
      em_dash: DASH,
      dates: DATES,
      numbers: NUMBERS,
    };
    const found = lists[rule]?.find((option) => option.value === shown);
    if (found) return found.label;
    return shown === "keep" ? t("typography.keep") : String(shown ?? "");
  }

  /** The title of each rule, for the relink question. */
  const TITLES: Record<Rule, MessageKey> = {
    space_before: "typography.space",
    quotes: "typography.quotes",
    apostrophe: "typography.apostrophe",
    ellipsis: "typography.ellipsis",
    em_dash: "typography.dash",
    dates: "typography.dates",
    numbers: "typography.numbers",
    hyphenation: "typography.hyphenation",
  };

  const choices = (pairs: [string, MessageKey, MessageKey?][]): SelectOption[] =>
    pairs.map(([option, label, hint]) => ({ value: option, label: t(label), hint: hint ? t(hint) : undefined }));

  const SPACE = $derived(
    choices([
      ["thin", "typography.spaceThin", "typography.spaceThinHint"],
      ["nbsp", "typography.spaceNbsp", "typography.spaceNbspHint"],
      ["none", "typography.spaceNone"],
      ["keep", "typography.keep"],
    ]),
  );
  const QUOTES = $derived(
    choices([
      ["french", "typography.quotesFrench", "typography.quotesFrenchHint"],
      ["english", "typography.quotesEnglish", "typography.quotesEnglishHint"],
      ["german", "typography.quotesGerman", "typography.quotesGermanHint"],
      ["keep", "typography.keepQuotes"],
    ]),
  );
  const DASH = $derived(
    choices([
      ["semicolon", "typography.dashSemicolon"],
      ["comma", "typography.dashComma"],
      ["colon", "typography.dashColon"],
      ["en_dash", "typography.dashEnDash", "typography.dashEnDashHint"],
      ["parentheses", "typography.dashParentheses"],
    ]),
  );
  const NUMBERS = $derived(
    choices([
      ["french", "typography.numbersFrench", "typography.numbersFrenchHint"],
      ["german", "typography.numbersGerman", "typography.numbersGermanHint"],
      ["english", "typography.numbersEnglish", "typography.numbersEnglishHint"],
      ["plain", "typography.numbersPlain", "typography.numbersPlainHint"],
      ["keep", "typography.keep"],
    ]),
  );
  const DATES = $derived<SelectOption[]>([
    ...[...new Set([...DATE_FORMATS, ...(value("dates") && value("dates") !== "keep" ? [value("dates") ?? ""] : [])])].map(
      (format) => ({ value: format, label: examples[format] ?? format, hint: fromLdml(format) }),
    ),
    { value: "keep", label: t("typography.keep") },
  ]);
</script>

{#snippet linkButton()}
  <IconButton
    icon={linked ? "link" : "unlink"}
    size="small"
    label={t(linked ? "typography.linkedTip" : "typography.unlinkedTip", { language: languageInText(lang) })}
    onclick={() => (linked ? unlink() : (relinking = true))}
  />
{/snippet}

<div class="head">
  <h3>{t("editor.typography")} <span class="hint">{t("typography.intro")}</span></h3>
  {#if editor.languages.length > 0}
    <div class="tools">
      {#if editor.hasTheme && variant}
        <SegmentedControl
          options={[
            { value: "word", label: t("parts.word") },
            { value: "theme", label: t("parts.theme") },
          ]}
          bind:value={part}
          joined={linked}
          between={linkButton}
          label={t("typography.part")}
        />
      {/if}
      <VariantSwitch {editor} {attempt} />
    </div>
  {/if}
</div>

{#if !variant}
  <p class="hint">{t("editor.templateFirst")}</p>
{:else}
  <p class="sample" aria-live="polite">{sample}</p>

  <div class="master">
    <Switch checked={enabled} onchange={setEnabled} hint={t("typography.enabledHint")}>
      {t("typography.enabled")}
    </Switch>
    {#if !enabled}<p class="off-note">{t("typography.disabledNote")}</p>{/if}
  </div>

  <!-- Turned off, the rules keep their values for later but cannot change. -->
  <fieldset class="rules" disabled={!enabled}>
    <legend class="sr-only">{t("editor.typography")}</legend>
    {#snippet origin(rule: Rule)}
      {#if typography[rule] === undefined}
        <span class="default">{t("typography.languageDefault")}</span>
      {:else}
        <button type="button" class="reset" onclick={() => reset(rule)}>{t("typography.reset")}</button>
      {/if}
    {/snippet}

    <!-- Where the other part's rules differ: its value, on the origin line. -->
    {#snippet other(rule: Rule)}
      {#if others.has(rule)}
        <span class="other">
          {t(editsTheme ? "typography.wordValue" : "typography.themeValue", { value: valueLabel(rule, others.get(rule)) })}
        </span>
      {/if}
    {/snippet}

    <div class="rule" class:differs={others.has("space_before")}>
      <div class="about">
        <span class="title">{t("typography.space")}</span>
        <span class="hint">{t("typography.spaceHint")}</span>
        {@render origin("space_before")}
      </div>
      <div class="control">
        <Select options={SPACE} value={value("space_before") ?? ""} onchange={(next) => set("space_before", next as api.SpaceBefore)} />
      </div>
      {@render other("space_before")}
    </div>

    <div class="rule" class:differs={others.has("quotes")}>
      <div class="about">
        <span class="title">{t("typography.quotes")}</span>
        <span class="hint">{t("typography.quotesHint")}</span>
        {@render origin("quotes")}
      </div>
      <div class="control">
        <Select options={QUOTES} value={value("quotes") ?? ""} onchange={(next) => set("quotes", next as api.Quotes)} />
      </div>
      {@render other("quotes")}
    </div>

    <div class="rule">
      <Switch
        checked={value("apostrophe") ?? false}
        onchange={(on) => set("apostrophe", on)}
        hint={t("typography.apostropheHint")}
      >
        {t("typography.apostrophe")}
      </Switch>
      {@render origin("apostrophe")}
      {@render other("apostrophe")}
    </div>

    <div class="rule">
      <Switch checked={value("ellipsis") ?? false} onchange={(on) => set("ellipsis", on)} hint={t("typography.ellipsisHint")}>
        {t("typography.ellipsis")}
      </Switch>
      {@render origin("ellipsis")}
      {@render other("ellipsis")}
    </div>

    <div class="rule dash" class:differs={others.has("em_dash")}>
      <div class="about">
        <span class="title">{t("typography.dash")}</span>
        <span class="hint">{t("typography.dashHint")}</span>
        {@render origin("em_dash")}
      </div>
      <div class="toggle">
        <Switch
          checked={value("em_dash") !== "keep"}
          onchange={(on) => set("em_dash", on ? "semicolon" : "keep")}
        >
          <span class="sr-only">{t("typography.dash")}</span>
        </Switch>
      </div>
      <div class="control">
        <Select
          options={DASH}
          value={value("em_dash") === "keep" ? "" : (value("em_dash") ?? "")}
          disabled={value("em_dash") === "keep"}
          onchange={(next) => set("em_dash", next as api.EmDash)}
        />
      </div>
      {@render other("em_dash")}
    </div>

    <div class="rule" class:differs={others.has("dates")}>
      <div class="about">
        <span class="title">{t("typography.dates")}</span>
        <span class="hint">{t("typography.datesHint")}</span>
        {@render origin("dates")}
      </div>
      <div class="control">
        <Select options={DATES} value={value("dates") ?? ""} onchange={(next) => set("dates", next)} />
      </div>
      {@render other("dates")}
    </div>

    <div class="rule" class:differs={others.has("numbers")}>
      <div class="about">
        <span class="title">{t("typography.numbers")}</span>
        <span class="hint">{t("typography.numbersHint")}</span>
        {@render origin("numbers")}
      </div>
      <div class="control">
        <Select options={NUMBERS} value={value("numbers") ?? ""} onchange={(next) => set("numbers", next as api.Numbers)} />
      </div>
      {@render other("numbers")}
    </div>

    <div class="rule">
      <Switch
        checked={value("hyphenation") ?? false}
        onchange={(on) => set("hyphenation", on)}
        hint={t("typography.hyphenationHint")}
      >
        {t("typography.hyphenation")}
      </Switch>
      {@render origin("hyphenation")}
      {@render other("hyphenation")}
    </div>
  </fieldset>

  <!-- Not typography rules: the formulas and diagrams are written whatever the switch says. -->
  <div class="rules">
    <div class="rule">
      <Switch checked={isOn(variant.options, "math")} onchange={(on) => setOn(variant, "math", on)} hint={t("typography.mathHint")}>
        {t("typography.math")}
      </Switch>
    </div>

    <div class="rule">
      <Switch
        checked={isOn(variant.options, "mermaid")}
        onchange={(on) => setOn(variant, "mermaid", on)}
        hint={t("typography.mermaidHint")}
      >
        {t("typography.mermaid")}
      </Switch>
    </div>
  </div>
{/if}

{#if relinking && variant}
  {#await import("./RelinkDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: RelinkDialog }}
    <RelinkDialog
      name={editor.family.name}
      language={languageInText(lang)}
      changes={typographyDifferences(variant, defaults).map((difference) => ({
        title: t(TITLES[difference.rule]),
        from: valueLabel(difference.rule, difference.theme),
        to: valueLabel(difference.rule, difference.word),
      }))}
      onrelink={relink}
      onclose={() => (relinking = false)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

<style>
  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 8px 12px;
  }

  .tools {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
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

  .sample {
    position: sticky;
    top: 0;
    z-index: 1;
    margin: 0;
    padding: 9px 12px;
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius);
    background: var(--fill);
    color: var(--head);
    font-family: Georgia, "Times New Roman", serif;
    font-size: 14px;
  }

  /* Two rules per row: a row has one height, its titles start at the same top, and its
     divider runs across both columns, so the space between them is padding, not a gap. */
  .rules {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }

  .rules:disabled {
    opacity: 0.55;
  }

  .master {
    padding: 4px 0;
    border-bottom: 1px solid var(--rule);
  }

  .off-note {
    margin: 0 0 6px;
    color: var(--muted);
    font-size: 12px;
  }

  .rules > :nth-child(odd) {
    padding-right: 12px;
  }

  .rules > :nth-child(even) {
    padding-left: 12px;
  }

  /* A rule: its text, then its list in a column of fixed width on the right, so the lists
     and the switches of every row line up. The dash switch sits just before its list. A
     switch row spans the columns, and its "Language default" note comes under its text, as
     in the other rows. Every control is centred on the title line. */
  .rule {
    --title-line: calc(13.5px * 1.45);
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto clamp(150px, 48%, 200px);
    align-items: start;
    align-content: start;
    gap: 1px 12px;
    padding: 10px 0;
    border-bottom: 1px solid var(--rule);
  }

  .rule > :global(.switch-row) {
    grid-column: 1 / -1;
    align-items: flex-start;
  }

  .control,
  .toggle {
    display: grid;
    align-content: center;
    height: var(--title-line);
  }

  .about,
  .rule > .default,
  .rule > .reset {
    grid-column: 1 / 3;
  }

  .rule > .default,
  .rule > .reset {
    justify-self: start;
  }

  .dash .about {
    grid-column: 1;
  }

  /* A rule whose value differs in the other part names that value on its origin line. */
  .differs .about {
    grid-row: span 2;
  }

  .other {
    grid-column: 3;
    align-self: end;
    padding-left: 13px;
    color: var(--muted);
    font-size: 11px;
  }

  .toggle {
    grid-column: 2;
  }

  .about {
    display: flex;
    flex-direction: column;
    gap: 1px;
    min-width: 0;
  }

  .title {
    color: var(--head);
    font-size: 13.5px;
  }

  .control {
    grid-column: 3;
    min-width: 0;
  }

  .default {
    color: var(--muted);
    font-size: 11px;
  }

  .reset {
    align-self: flex-start;
    padding: 0;
    border: 0;
    background: none;
    color: var(--link);
    font-size: 11.5px;
    cursor: pointer;
  }

  @media (max-width: 1099.98px) {
    .rules {
      grid-template-columns: minmax(0, 1fr);
    }

    .rules > :nth-child(n) {
      padding-right: 0;
      padding-left: 0;
    }
  }

  /* Short window: the sample keeps less of the height. */
  @media (max-height: 640px) {
    .sample {
      padding: 6px 10px;
      font-size: 13px;
    }
  }
</style>
