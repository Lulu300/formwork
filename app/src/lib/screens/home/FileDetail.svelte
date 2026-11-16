<!-- The detail of a file chosen in a pinned folder (01-02, 01-06): the cover of its
     profile (a static picture, D11) next to the document's own title, author and date, the
     profile and its language, the last conversion, the files to open (Markdown, Word, PDF)
     and "Convert again". -->
<script lang="ts">
  import * as api from "$lib/api";
  import { openFile } from "$lib/convert";
  import { reconvert } from "$lib/history.svelte";
  import { fieldLabel, t } from "$lib/i18n/current.svelte";
  import { findProfile } from "$lib/profiles.svelte";
  import { languageName } from "$lib/profiles";
  import ProfileCover from "$lib/screens/profiles/ProfileCover.svelte";
  import { appSettings } from "$lib/settings.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";
  import FormatTag from "./FormatTag.svelte";
  import { FORMAT_NAMES, dayAndTime, openTargets, profileTitle } from "./home";

  interface Props {
    item: api.FolderItem;
    /** The profile of the pinned folder; `null` for the default profile. */
    folderProfile: api.FolderProfile | null;
    /** Runs after the file was converted again. */
    onconverted: () => void;
  }

  let { item, folderProfile, onconverted }: Props = $props();

  let summary = $state<api.DocumentSummary | null>(null);

  $effect(() => {
    const path = item.path;
    let stale = false;
    summary = null;
    api.documentSummary(path).then(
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
  /** The profile of the file: its last conversion's, else the one it names, else the folder's, else the default. */
  const profileId = $derived(
    conversion?.profile ??
      summary?.profile ??
      folderProfile?.id ??
      appSettings.settings.default_profile ??
      "default",
  );
  const family = $derived(findProfile(profileId));
  const lang = $derived.by(() => {
    const variants = Object.keys(family?.variants ?? {});
    const wanted = [conversion?.lang, folderProfile?.lang, summary?.lang?.lang, summary?.lang?.lang.split("-")[0]];
    return wanted.find((code) => code && variants.includes(code)) ?? family?.default_lang ?? "";
  });
  const targets = $derived(openTargets(item.path, conversion));

  function lastConversion(): string {
    if (!conversion) return t("home.never");
    const when = dayAndTime(conversion.time, document.documentElement.lang || "en");
    const converted = t("home.convertedOn", when);
    return conversion.status === "modified" ? `${converted} · ${t("home.modifiedSince")}` : converted;
  }

  async function open(path: string) {
    try {
      await api.openPath(path);
    } catch (failure) {
      showToast({ message: t("error.prefix", { message: api.commandError(failure).message }), tone: "error" });
    }
  }

  async function again() {
    if (!conversion) {
      openFile(item.path, folderProfile ? { folderProfile: { id: folderProfile.id, lang: folderProfile.lang ?? undefined } } : undefined);
      return;
    }
    if (await reconvert(conversion)) onconverted();
  }
</script>

<div class="detail">
  <div class="cover">
    {#if family}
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
        <dd>{summary.date}</dd>
      {/if}
    </dl>
  </div>

  <div class="profile">
    <p class="caption">{t("home.profile")}</p>
    <p class="name">{profileTitle(family, profileId)}</p>
    {#if lang}
      <p class="lang"><span class="code mono">{lang.toUpperCase()}</span>{languageName(lang, document.documentElement.lang || "en")}</p>
    {/if}
    <p class="last">{lastConversion()}</p>
  </div>

  <div class="actions">
    <span class="caption">{t("home.open")}</span>
    {#each targets as target (target.path)}
      <Button size="small" title={target.path} onclick={() => open(target.path)}>
        <FormatTag format={target.format} />
        {FORMAT_NAMES[target.format]}
      </Button>
    {/each}
    <Button size="small" variant="outline" onclick={again}>
      <Icon name="refresh" size={14} />
      {t("home.reconvert")}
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
  @container app (max-width: 1099.98px) {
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
