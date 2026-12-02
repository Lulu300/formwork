<!-- The recent files of the home page: the files converted last with their profile, their
     state and the formats written (each opens its file), "Retry the PDF" after a failed
     PDF, a button to convert again, and the "Last N" menu, which the Settings count
     follows. -->
<script lang="ts">
  import * as api from "$lib/api";
  import { fileName, inputFormat } from "$lib/convert";
  import { history, pdfRetries, retryPdf } from "$lib/history.svelte";
  import { t, uiLanguage } from "$lib/i18n/current.svelte";
  import { reconvertFromHome, themeLabel } from "$lib/pinned.svelte";
  import { findProfile } from "$lib/profiles.svelte";
  import { showFailure } from "$lib/screens/settings/save.svelte";
  import { recentCountChoices } from "$lib/screens/settings/sections";
  import { changeSettings, appSettings } from "$lib/settings.svelte";
  import Button from "$lib/ui/Button.svelte";
  import IconButton from "$lib/ui/IconButton.svelte";
  import Select from "$lib/ui/Select.svelte";
  import FormatTag from "./FormatTag.svelte";
  import {
    conversionFormatName,
    languageTag,
    openTargets,
    pdfRetry,
    profileLabel,
    shortWhen,
    shownRecents,
    statusText,
    statusTone,
  } from "./home";

  interface Props {
    /** Opens a recent file, or asks what to do when it is missing. */
    onopen: (conversion: api.Conversion) => void;
  }

  let { onopen }: Props = $props();

  const id = $props.id();
  const recents = $derived(shownRecents(history.recents, appSettings.settings.recent_count));

  /**
   * The line under a file name: its profile name (`lead`), then its language and when
   * (`rest`), or "Word to Markdown" and when; `title` names the profile in full, with its
   * organization.
   */
  function meta(conversion: api.Conversion): { lead: string; rest: string; title: string } {
    const when = shortWhen(conversion.time, Date.now(), uiLanguage());
    if (inputFormat(conversion.input) === "docx") {
      const lead = t("home.wordToMarkdown");
      return { lead, rest: ` · ${when}`, title: `${lead} · ${when}` };
    }
    const profile = conversion.theme
      ? themeLabel(conversion.theme)
      : profileLabel(findProfile(conversion.profile), conversion.profile);
    const lang = languageTag(conversion.lang);
    const rest = lang ? ` · ${lang} · ${when}` : ` · ${when}`;
    return { lead: profile.name, rest, title: profile.title + rest };
  }

  function status(conversion: api.Conversion): string {
    const text = statusText(conversion, uiLanguage());
    return t(text.key, text.params);
  }

  async function open(path: string) {
    try {
      await api.openPath(path);
    } catch (failure) {
      showFailure(failure);
    }
  }

  async function count(value: string) {
    try {
      await changeSettings({ recent_count: Number(value) });
    } catch (failure) {
      showFailure(failure);
    }
  }
</script>

<section class="recent" aria-labelledby="{id}-title">
  <header>
    <h2 class="eyebrow" id="{id}-title">{t("home.recent")}</h2>
    <div class="count">
      <span class="sr-only" id="{id}-count">{t("home.recentCount")}</span>
      <Select
        labelledby="{id}-count"
        options={recentCountChoices(appSettings.settings.recent_count).map((value) => ({
          value: String(value),
          label: t("settings.recentLast", { count: value }),
        }))}
        value={String(appSettings.settings.recent_count)}
        onchange={count}
      />
    </div>
  </header>

  {#if recents.length === 0}
    <p class="empty">{t("home.recentEmpty")}</p>
  {:else}
    <ul>
      {#each recents as conversion (conversion.input)}
        {@const name = fileName(conversion.input)}
        {@const failed = pdfRetry(conversion)}
        {@const line = meta(conversion)}
        <li class="row">
          <button type="button" class="file" title={conversion.input} onclick={() => onopen(conversion)}>
            <FormatTag format={inputFormat(conversion.input) ?? "md"} />
            <span class="texts">
              <span class="name">{name}</span>
              <span class="meta" title={line.title}><span class="lead">{line.lead}</span><span>{line.rest}</span></span>
            </span>
          </button>
          <span class="status {statusTone(conversion)}" title={status(conversion)}>{status(conversion)}</span>
          <span class="actions">
            {#each openTargets(conversion.input, conversion).filter((target) => target.path !== conversion.input) as target (target.path)}
              <Button size="small" title={target.path} onclick={() => open(target.path)}>
                {conversionFormatName(target.format, conversion, uiLanguage())}
              </Button>
            {/each}
            {#if failed}
              <Button
                size="small"
                title={failed.changed ? t("home.retryChanged") : undefined}
                disabled={pdfRetries.running !== null}
                onclick={() => retryPdf(failed)}
              >
                {t("work.retryPdf")}
              </Button>
            {/if}
            {#if conversion.status !== "missing"}
              <IconButton
                icon="refresh"
                size="small"
                label={t("home.reconvertFile", { name })}
                onclick={() => reconvertFromHome(conversion)}
              />
            {/if}
          </span>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .recent {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 0;
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 0 4px;
  }

  .eyebrow {
    margin: 0;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.16em;
    text-transform: uppercase;
  }

  .count {
    width: 140px;
  }

  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 6px 10px 6px 4px;
    border-radius: 8px;
  }

  .row + .row {
    box-shadow: 0 -1px 0 var(--rule);
  }

  .row:hover {
    background: var(--hover);
    box-shadow: none;
  }

  .row:hover + .row {
    box-shadow: none;
  }

  .file {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 12px;
    min-width: 0;
    padding: 4px 6px;
    border: 0;
    border-radius: 6px;
    background: none;
    text-align: left;
    cursor: pointer;
  }

  .texts {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .name {
    overflow: hidden;
    color: var(--head);
    font-size: 14px;
    font-weight: 600;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* The profile name gives way first: the language and the time stay in view. */
  .meta {
    display: flex;
    overflow: hidden;
    color: var(--muted);
    font-size: 12px;
    white-space: pre;
  }

  .meta > span {
    flex: none;
  }

  .meta > .lead {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .status {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 7px;
    color: var(--muted);
    font-size: 12.5px;
    white-space: nowrap;
  }

  .status::before {
    content: "";
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--line-in);
  }

  .status.ok::before {
    background: var(--jade);
  }

  .status.changed {
    color: var(--ink);
  }

  .status.changed::before {
    background: var(--warn);
  }

  .actions {
    display: flex;
    flex: none;
    align-items: center;
    gap: 6px;
  }

  .empty {
    margin: 0;
    padding: 18px 4px;
    color: var(--muted);
    font-size: 13px;
  }

  /* T0: the state as its dot alone, so the file name keeps its room. */
  @media (max-width: 1099.98px) {
    .status {
      font-size: 0;
      gap: 0;
    }
  }
</style>
