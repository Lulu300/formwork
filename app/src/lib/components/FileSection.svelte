<!-- 01 File, in the source card of the work screen: the file open, and "Change…", which
     picks another one. Under it, what the file says about itself, as `formwork info` reads
     it (its language and where that comes from, the profile it names), with "Info" for the
     whole summary and, for a Markdown file, "Check" (WP-187b). -->
<script lang="ts">
  import type { DocumentSummary } from "$lib/api/home";
  import { fileName, folderOf } from "$lib/convert";
  import { languageSource } from "$lib/document-tools";
  import { t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import PathField from "$lib/ui/PathField.svelte";

  interface Props {
    path: string;
    /** The file cannot change now (a conversion runs). */
    disabled: boolean;
    /** What the file says about itself; `null` until read, or when it cannot be. */
    summary?: DocumentSummary | null;
    /** Opens the file dialog. */
    onchoose: () => void;
    /** Shows the whole summary. */
    oninfo?: () => void;
    /** Checks the file; absent for a Word file. */
    oncheck?: () => void;
  }

  let { path, disabled, summary = null, onchoose, oninfo, oncheck }: Props = $props();
</script>

<div class="cell">
  <h2 class="step-title"><span class="step">01</span>{t("file.heading")}</h2>
  <PathField name={fileName(path)} path={folderOf(path)}>
    <Button {disabled} onclick={onchoose}>{t("work.change")}</Button>
  </PathField>
  <div class="about">
    <p class="meta">
      {#if summary?.lang}
        <span><span class="code">{summary.lang.lang}</span> · {t(languageSource(summary.lang.source))}</span>
      {/if}
      {#if summary?.profile}
        <span>{t("info.names", { id: summary.profile })}</span>
      {/if}
    </p>
    {#if oninfo}
      <Button size="small" disabled={!summary} onclick={oninfo}>{t("info.button")}</Button>
    {/if}
    {#if oncheck}
      <Button size="small" {disabled} onclick={oncheck}>{t("fileCheck.button")}</Button>
    {/if}
  </div>
</div>

<style>
  .cell {
    min-width: 0;
  }

  .about {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 8px;
  }

  .meta {
    display: flex;
    flex: 1;
    flex-wrap: wrap;
    gap: 2px 12px;
    min-width: 0;
    margin: 0;
    color: var(--muted);
    font-size: 12px;
  }

  .code {
    font-family: var(--font-mono);
    font-size: 11.5px;
  }
</style>
