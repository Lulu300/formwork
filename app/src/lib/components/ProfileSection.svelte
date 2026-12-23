<!-- 02 Profile, in the source card of the work screen: a small cover (a click shows the
     template pages large), the profile name over its organization, kind and what it
     produces, with "Change", which opens the picker, the language switch of a profile
     with several variants, and "New Markdown document", a starter for that profile and
     language. A built-in theme shows its sketch and name, and the language it writes in,
     the document's as found, which a list changes; it has no starter. -->
<script lang="ts">
  import type { BuiltInTheme } from "#lib/api/convert.ts";
  import type { ProfileFamily } from "#lib/api/profile.ts";
  import type { MessageKey } from "#lib/i18n/index.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { type Parts, familyParts } from "#lib/parts.ts";
  import { knownLanguage, LANGUAGES, languageName, profileDetails, profileTitle } from "../profiles/list";
  import ThemeCover from "#lib/screens/picker/ThemeCover.svelte";
  import ProfileCover from "#lib/screens/profiles/ProfileCover.svelte";
  import SegmentedControl from "#lib/ui/SegmentedControl.svelte";
  import Select, { type SelectOption } from "#lib/ui/Select.svelte";
  import type { WorkProfile } from "#lib/work.svelte.ts";

  interface Props {
    /** The profile, or a built-in theme with `theme`. */
    profile?: ProfileFamily;
    /** A built-in theme, used instead of a profile. */
    theme?: BuiltInTheme;
    lang: string;
    /** Why this profile is used: shown after the heading. */
    reason: WorkProfile["reason"];
    /** Problems to show under the profile, e.g. a profile the file names that is not installed. */
    notes: string[];
    disabled: boolean;
    onchange: () => void;
    onvariant: (lang: string) => void;
    onzoom: () => void;
    /** Writes a Markdown starter of the profile in `lang`; a built-in theme has none. */
    onstarter: () => void;
  }

  let { profile, theme, lang, reason, notes, disabled, onchange, onvariant, onzoom, onstarter }: Props = $props();

  const REASONS: Partial<Record<WorkProfile["reason"], MessageKey>> = {
    file: "work.fromFile",
    folder: "work.fromFolder",
    default: "work.fromDefault",
  };
  const PARTS: Record<Parts, MessageKey> = { word: "parts.word", theme: "parts.theme", "word+theme": "parts.both" };
  const why = $derived(REASONS[reason]);
  const languages = $derived(profile ? Object.keys(profile.variants) : []);
  const name = $derived(profile?.name ?? theme?.name ?? "");
  const title = $derived(profile ? profileTitle(profile) : name);
  const sub = $derived(profile ? profileDetails(profile, t(PARTS[familyParts(profile)])) : t("work.builtInTheme"));
  /** A built-in theme writes in any language: the one of the document as found, which the user may change. */
  const themeLanguage = $derived(knownLanguage(lang.split("-")[0].toLowerCase()));
  const themeLanguages = $derived<SelectOption[]>([
    ...(themeLanguage ? [] : [{ value: "", label: t("work.languageUnknown") }]),
    ...[...LANGUAGES, ...(LANGUAGES.includes(themeLanguage) || !themeLanguage ? [] : [themeLanguage])].map((code) => ({
      value: code,
      label: languageName(code),
    })),
  ]);
</script>

<div class="cell">
  <h2 class="step-title">
    <span class="step">02</span>{t("profile.heading")}
    {#if why}<span class="why">· {t(why)}</span>{/if}
  </h2>
  <div class="row">
    {#if profile}
      <button type="button" class="thumb" title={t("work.zoom")} aria-label={t("work.zoom")} onclick={onzoom}>
        <ProfileCover id={profile.id} {lang} name={profile.name} />
      </button>
    {:else if theme}
      <span class="thumb sketch"><ThemeCover id={theme.id} name={theme.name} /></span>
    {/if}
    <button
      type="button"
      class="field"
      {title}
      {disabled}
      onclick={onchange}
      aria-label={t("work.changeProfile", { name: title })}
    >
      <span class="text">
        <span class="name">{name}</span>
        {#if sub}<span class="sub">{sub}</span>{/if}
      </span>
      <span class="change">{t("work.changeShort")}</span>
    </button>
    {#if theme}
      <span class="theme-language">
        <span class="sr-only" id="theme-language">{t("work.themeLanguage")}</span>
        <Select options={themeLanguages} value={themeLanguage} onchange={onvariant} labelledby="theme-language" />
      </span>
    {:else if languages.length > 1}
      <SegmentedControl
        options={languages.map((code) => ({ value: code, label: code.toUpperCase() }))}
        value={lang}
        onchange={onvariant}
        label={t("work.variant", { lang: languageName(lang) })}
      />
    {/if}
  </div>
  {#if profile}
    <button type="button" class="starter" title={t("starter.newHint")} {disabled} onclick={onstarter}>
      {t("starter.new")}
    </button>
  {/if}
  {#each notes as note, index (index)}
    <p class="note">{note}</p>
  {/each}
</div>

<style>
  .cell {
    min-width: 0;
  }

  .why {
    color: var(--muted);
    font-size: 12px;
    font-weight: 400;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .thumb {
    flex: none;
    width: 34px;
    padding: 0;
    border: 0;
    background: none;
    cursor: zoom-in;
  }

  .thumb.sketch {
    cursor: default;
  }

  .thumb:not(.sketch):hover :global(.cover) {
    box-shadow: 0 0 0 1.5px var(--jade);
  }

  .theme-language {
    flex: none;
    width: 140px;
  }

  .field {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 10px;
    min-width: 0;
    min-height: 46px;
    padding: 5px 12px 5px 10px;
    border: 1px solid var(--fld-edge);
    border-radius: var(--radius);
    background: var(--fld-bg);
    color: inherit;
    text-align: left;
    cursor: pointer;
  }

  .field:hover:not(:disabled) {
    border-color: var(--fld-hot);
  }

  .text {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    line-height: 1.3;
  }

  .name,
  .sub {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name {
    color: var(--head);
    font-size: 14px;
    font-weight: 600;
  }

  .sub {
    color: var(--muted);
    font-size: 11px;
  }

  .change {
    flex: none;
    color: var(--link);
    font-size: 12.5px;
    font-weight: 600;
  }

  .starter {
    margin: 6px 0 0 42px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--link);
    font-size: 12px;
    font-weight: 600;
    cursor: pointer;
  }

  .starter:disabled {
    color: var(--muted);
    cursor: default;
  }

  .note {
    margin: 8px 0 0;
    color: var(--warn);
    font-size: 12px;
    overflow-wrap: anywhere;
  }
</style>
