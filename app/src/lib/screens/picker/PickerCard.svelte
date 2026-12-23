<!-- One profile of the picker: its cover with what it produces, name, organization · kind
     and languages. A click on the cover picks the profile in `lang`; a language pill picks
     another variant. A built-in theme shows its sketch, name and purpose, without languages. -->
<script lang="ts">
  import type { BuiltInTheme } from "#lib/api/convert.ts";
  import type { ProfileFamily } from "#lib/api/profile.ts";
  import PartsChip from "#lib/components/PartsChip.svelte";
  import { t } from "#lib/i18n/current.svelte.ts";
  import { familyParts } from "#lib/parts.ts";
  import { profileDetails, profileTitle } from "#lib/profiles/list.ts";
  import { languageInText } from "#lib/profiles.svelte.ts";
  import ProfileCover from "#lib/screens/profiles/ProfileCover.svelte";
  import LangPills from "#lib/ui/LangPills.svelte";
  import ThemeCover from "./ThemeCover.svelte";

  interface Props {
    /** The profile, or a built-in theme with `theme`. */
    profile?: ProfileFamily;
    /** A built-in theme, shown instead of a profile. */
    theme?: BuiltInTheme;
    /** The variant a click on the cover picks, and the cover shows. */
    lang: string;
    /** A mark on the cover, e.g. "Current". */
    mark?: string;
    /** Picks the profile in a language; without it the pills only show the languages. */
    onpick: (lang: string) => void;
    /** The languages are shown, not picked one by one (the default profile has no variant). */
    whole?: boolean;
  }

  let { profile, theme, lang, mark, onpick, whole = false }: Props = $props();

  const languages = $derived(profile ? Object.keys(profile.variants) : []);
  const name = $derived(profile?.name ?? theme?.name ?? "");
  const title = $derived(profile ? profileTitle(profile) : name);
  const sub = $derived(profile ? profileDetails(profile) : (theme?.purpose ?? ""));
  const label = $derived(
    theme
      ? t("picker.useTheme", { name })
      : whole
        ? t("picker.useWhole", { name: title })
        : t("picker.use", { name: title, lang: lang.toUpperCase() }),
  );
</script>

<div class="card" class:marked={mark}>
  <button type="button" class="thumb" data-picker-card aria-label={label} onclick={() => onpick(lang)}>
    {#if profile}
      <ProfileCover id={profile.id} {lang} name={profile.name} />
    {:else if theme}
      <ThemeCover id={theme.id} name={theme.name} />
    {/if}
    <span class="parts"><PartsChip parts={profile ? familyParts(profile) : "theme"} /></span>
    {#if mark}<span class="mark">{mark}</span>{/if}
  </button>
  <b class="name" title={name}>{name}</b>
  {#if sub}<span class="sub" title={sub}>{sub}</span>{/if}
  {#if theme}
    <!-- A built-in theme has no languages: it takes the document's. -->
  {:else if whole || languages.length === 1}
    <LangPills {languages} label={t("profiles.languages")} />
  {:else}
    <div class="pills" role="group" aria-label={t("profiles.languages")}>
      {#each languages as code (code)}
        <button
          type="button"
          class="pill"
          class:on={code === lang}
          title={t("picker.useIn", { lang: languageInText(code) })}
          aria-label={t("picker.use", { name: title, lang: code.toUpperCase() })}
          onclick={() => onpick(code)}
        >
          {code.toUpperCase()}
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .thumb {
    position: relative;
    display: block;
    margin-bottom: 6px;
    padding: 0;
    border: 0;
    border-radius: 3px;
    background: none;
    cursor: pointer;
  }

  .thumb:hover :global(.cover),
  .thumb:focus-visible :global(.cover) {
    border-radius: 3px;
    box-shadow: 0 0 0 1.5px var(--jade);
  }

  .thumb:focus-visible {
    outline: 2.5px solid var(--focus);
    outline-offset: 3px;
  }

  .marked .thumb :global(.cover) {
    border-radius: 3px;
    box-shadow: 0 0 0 2px var(--jade);
  }

  .parts {
    position: absolute;
    top: 5px;
    left: 5px;
    display: flex;
    max-width: calc(100% - 10px);
  }

  .mark {
    position: absolute;
    bottom: -8px;
    left: 50%;
    padding: 2px 8px;
    transform: translateX(-50%);
    border-radius: 9px;
    background: var(--pin);
    color: #fff;
    font-size: 10.5px;
    font-weight: 600;
    white-space: nowrap;
  }

  :global(:is([data-theme="dark"], [data-theme="oled"])) .mark {
    background: var(--jade);
    color: var(--bg);
  }

  .name,
  .sub {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name {
    margin-top: 2px;
    color: var(--head);
    font-size: 12.5px;
    font-weight: 600;
  }

  .sub {
    color: var(--muted);
    font-size: 11px;
  }

  .pills {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 5px;
  }

  .card > :global(.pills) {
    margin-top: 5px;
  }

  .pill {
    display: inline-grid;
    place-items: center;
    height: 20px;
    padding: 0 6px;
    border: 0;
    border-radius: 4px;
    background: transparent;
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--muted);
    font-family: var(--font-mono);
    font-size: 10px;
    font-weight: 600;
    cursor: pointer;
  }

  .pill:hover {
    color: var(--head);
    box-shadow: inset 0 0 0 1px var(--jade);
  }

  .pill.on {
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1.5px var(--jade);
    color: var(--title);
  }
</style>
