<!-- The document tool window open over the work screen, each loaded on demand:
     "New version", the history editor, Check or the file's information. -->
<script lang="ts">
  import type { Form } from "#lib/api/documents.ts";
  import type { DocumentSummary } from "#lib/api/home.ts";
  import type { VersionTable } from "#lib/api/profile.ts";
  import type { Warning } from "#lib/api/results.ts";
  import { type DocumentTool, nextAuthor } from "#lib/document-tools.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import LoadFailed from "#lib/ui/LoadFailed.svelte";
  import Spinner from "#lib/ui/Spinner.svelte";

  interface Props {
    tool: DocumentTool;
    /** The file. */
    input: string;
    /** Its form; the version tools wait for it. */
    form: Form | null;
    /** What it says about itself; its information waits for it. */
    summary: DocumentSummary | null;
    /** The version table of the profile variant. */
    table: VersionTable | undefined;
    /** The language of the document. */
    lang: string;
    /** The file was written, with a message and any warning. */
    ondone: (message: string, warnings: Warning[]) => void;
    /** Reads the form again after a refused save. */
    onrefresh: () => Promise<Form | null>;
    onclose: () => void;
  }

  let { tool, input, form, summary, table, lang, ondone, onrefresh, onclose }: Props = $props();
</script>

{#if tool === "version" && form}
  {#await import("./NewVersionDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: NewVersionDialog }}
    <NewVersionDialog
      {input}
      author={nextAuthor(form.history, form.author)}
      ondone={(bumped) => ondone(t("version.done", { version: bumped.value }), bumped.warnings)}
      {onclose}
    />
  {:catch}
    <LoadFailed />
  {/await}
{:else if tool === "history" && form}
  {#await import("./HistoryDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: HistoryDialog }}
    <HistoryDialog
      {input}
      history={form.history}
      hash={form.hash}
      {table}
      author={nextAuthor(form.history, form.author)}
      {lang}
      ondone={(saved) => ondone(t("history.saved"), saved.warnings)}
      {onrefresh}
      {onclose}
    />
  {:catch}
    <LoadFailed />
  {/await}
{:else if tool === "check"}
  {#await import("./CheckDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: CheckDialog }}
    <CheckDialog {input} {onclose} />
  {:catch}
    <LoadFailed />
  {/await}
{:else if tool === "info" && summary}
  {#await import("./InfoDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: InfoDialog }}
    <InfoDialog {input} {summary} {onclose} />
  {:catch}
    <LoadFailed />
  {/await}
{/if}
