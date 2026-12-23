<!-- The detail of a file chosen in a pinned folder (01-02, 01-06): the cover of its
     profile (a static picture) next to the document's own title, author and date, the
     profile and its language, the last conversion (with a PDF that failed), the files to
     open (Markdown, Word, PDF), "Retry the PDF" after a failed PDF, and "Convert again", or
     "Convert" for a file never converted. -->
<script lang="ts">
  import type { DocumentSummary, FolderItem, FolderProfile } from "#lib/api/home.ts";
  import * as convertApi from "#lib/api/convert.ts";
  import * as homeApi from "#lib/api/home.ts";
  import { inputFormat } from "#lib/convert.ts";
  import { pdfRetries, retryPdf } from "#lib/history.svelte.ts";
  import { fieldLabel, t, uiLanguage } from "#lib/i18n/current.svelte.ts";
  import { defaultProfileId, openFromHome, reconvertFromHome, themeLabel } from "#lib/pinned.svelte.ts";
  import { findProfile } from "#lib/profiles.svelte.ts";
  import { languageName } from "#lib/profiles/list.ts";
  import ThemeCover from "#lib/screens/picker/ThemeCover.svelte";
  import ProfileCover from "#lib/screens/profiles/ProfileCover.svelte";
  import { showFailure } from "#lib/screens/settings/save.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import FormatTag from "./FormatTag.svelte";
  import { conversionFormatName, dayAndTime, documentDate, formatName, openTargets, pdfRetry, profileLabel } from "./home";

  interface Props {
    item: FolderItem;
    /** The profile of the pinned folder; `null` for the default profile. */
    folderProfile: FolderProfile | null;
  }

  let { item, folderProfile }: Props = $props();

  let summary = $state<DocumentSummary | null>(null);

  $effect(() => {
    const path = item.path;
    let stale = false;
    summary = null;
    homeApi.documentSummary(path).then(
      (read) => {
        if (!stale) summary = read;
      },
      () => undefined,
    );
    return () => {
      stale = true;
    };
  });

  const conversion = $derived(item.conversion);
  /** A pinned folder's built-in theme applies to Markdown files only; a Word file takes the default profile. */
  const folderTheme = $derived(folderProfile?.theme && inputFormat(item.path) === "md" ? folderProfile.id : null);
  /** The built-in theme of the file: its last conversion's, else its folder's when the file names no profile. */
  const themeId = $derived(conversion ? (conversion.theme ?? null) : !summary?.profile ? folderTheme : null);
  /** The profile of the file: its last conversion's, else the one it names, else the folder's, else the default. */
  const profileId = $derived(
    conversion?.profile ||
      summary?.profile ||
      (folderProfile?.theme ? null : folderProfile?.id) ||
      defaultProfileId(),
  );
  const family = $derived(themeId ? undefined : findProfile(profileId));
  const label = $derived(themeId ? themeLabel(themeId) : profileLabel(family, profileId));
  const lang = $derived.by(() => {
    const variants = Object.keys(family?.variants ?? {});
    const wanted = [conversion?.lang, folderProfile?.lang, summary?.lang?.lang, summary?.lang?.lang.split("-")[0]];
    return wanted.find((code) => code && variants.includes(code)) ?? family?.default_lang ?? "";
  });
  const targets = $derived(openTargets(item.path, conversion));
  const failed = $derived(pdfRetry(conversion));

  function lastConversion(): string {
    if (!conversion) return t("home.never");
    const when = dayAndTime(conversion.time, uiLanguage());
    const parts = [t("home.convertedOn", when)];
    if (conversion.status === "modified") parts.push(t("home.modifiedSince"));
    if (conversion.pdf_error) parts.push(t("work.pdfNotWritten"));
    return parts.join(" · ");
  }

  async function open(path: string) {
    try {
      await convertApi.openPath(path);
    } catch (failure) {
      showFailure(failure);
    }
  }

  async function again() {
    if (conversion) await reconvertFromHome(conversion);
    else await openFromHome(item.path);
  }

</script>

<div class="detail">
  <div class="cover">
    {#if themeId}
      <ThemeCover id={themeId} name={label.name} />
    {:else if family}
      <ProfileCover id={family.id} {lang} name={family.name} />
    {/if}
  </div>

  <div class="document">
    <p class="caption">{t("home.document")}</p>
    <p class="title">{summary?.title ?? t("home.untitled")}</p>
    <dl>
      {#if summary?.author.length}
        <dt>{fieldLabel("author")}</dt>
        <dd>{summary.author.join(", ")}</dd>
      {/if}
      {#if summary?.date}
        <dt>{fieldLabel("date")}</dt>
        <dd>{documentDate(summary.date, uiLanguage())}</dd>
      {/if}
    </dl>
  </div>

  <div class="profile">
    <p class="caption">{t("home.profile")}</p>
    <p class="name" title={label.title}>{label.name}</p>
    {#if lang}
      <p class="lang"><span class="code mono">{lang.toUpperCase()}</span>{languageName(lang)}</p>
    {/if}
    <p class="last">{lastConversion()}</p>
  </div>

  <div class="actions">
    <span class="caption">{t("home.open")}</span>
    {#each targets as target (target.path)}
      <Button size="small" title={target.path} onclick={() => open(target.path)}>
        <FormatTag format={target.format} />
        {conversion ? conversionFormatName(target.format, conversion, uiLanguage()) : formatName(target.format, uiLanguage())}
      </Button>
    {/each}
    {#if failed}
      {@const retry = failed}
      <Button
        size="small"
        title={retry.changed ? t("home.retryChanged") : undefined}
        disabled={pdfRetries.running !== null}
        onclick={() => retryPdf(retry)}
      >
        {t("work.retryPdf")}
      </Button>
    {/if}
    <Button size="small" variant="outline" onclick={again}>
      <Icon name="refresh" size={14} />
      {t(conversion ? "home.reconvert" : "home.convert")}
    </Button>
  </div>
</div>

<style>
  .detail {
    display: grid;
    grid-template-columns: var(--detail-cols);
    gap: 10px 20px;
    padding: 6px 12px 12px 34px;
  }

  .cover {
    grid-row: span 2;
  }

  p {
    margin: 0;
  }

  .caption {
    margin-bottom: 4px;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }

  .title {
    color: var(--title);
    font-size: 14px;
    font-weight: 600;
  }

  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 2px 12px;
    margin: 6px 0 0;
    font-size: 12.5px;
  }

  dt {
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.12em;
    line-height: 18px;
    text-transform: uppercase;
  }

  dd {
    margin: 0;
    overflow: hidden;
    color: var(--ink);
    text-overflow: ellipsis;
  }

  .name {
    color: var(--head);
    font-size: 13px;
    font-weight: 600;
  }

  .lang {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
    color: var(--ink);
    font-size: 12px;
  }

  .code {
    padding: 1px 4px;
    border-radius: 3px;
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--muted);
    font-size: 9.5px;
  }

  .last {
    margin-top: 6px;
    color: var(--muted);
    font-size: 11.5px;
    line-height: 1.4;
  }

  .actions {
    display: flex;
    grid-column: 2 / -1;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  .actions .caption {
    margin: 0 6px 0 0;
  }

  /* T0: the profile goes under the document, as in the design at 900 px. */
  @media (max-width: 1099.98px) {
    .detail {
      grid-template-columns: 76px minmax(0, 1fr);
    }

    .cover {
      grid-row: span 3;
    }

    .profile .caption {
      display: none;
    }
  }
</style>
