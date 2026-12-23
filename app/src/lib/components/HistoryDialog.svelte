<!-- The version history editor of the work screen: the whole `history` of the
     Markdown file as a table, one row per entry with the keys the profile's version table
     shows (every key without a version table), a calendar beside each date. Rows can be
     added, edited, moved and removed; the keys the table does not show stay as they are
     (TPL-37). Saving writes the history alone, the other lines of the front matter as
     written (FMT-09), and only while the file still holds the text the window was opened
     from: a file saved meanwhile is left as it is, the window says so (ENC-06) and shows
     its new history. The document's version stays the higher of `version` and the history
     (FMT-10). -->
<script lang="ts">
  import type { Form, HistoryEntry } from "#lib/api/documents.ts";
  import type { HistoryColumn, VersionTable } from "#lib/api/profile.ts";
  import type { Output } from "#lib/api/results.ts";
  import * as documentsApi from "#lib/api/documents.ts";
  import * as resultsApi from "#lib/api/results.ts";
  import { fileName } from "../convert";
  import {
    afterRefusal,
    historyColumns,
    historyEntries,
    historyRows,
    newRow,
    rowsWithoutVersion,
  } from "#lib/document-tools.ts";
  import { type MessageKey } from "#lib/i18n/format.ts";
  import { t } from "#lib/i18n/current.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import { isoDay } from "#lib/ui/calendar.ts";
  import DatePicker from "#lib/ui/DatePicker.svelte";
  import Icon from "#lib/ui/Icon.svelte";
  import IconButton from "#lib/ui/IconButton.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import { moveTag, removeTag } from "#lib/ui/tags.ts";

  interface Props {
    /** The Markdown file. */
    input: string;
    /** Its history, in the order written. */
    history: HistoryEntry[];
    /** The `hash` of the form `history` comes from. */
    hash: string;
    /** The version table of the profile variant; absent when it has none. */
    table?: VersionTable;
    /** The author of a new row. */
    author: string;
    /** The language of the calendar's day and month names. */
    lang: string;
    /** Runs with the save's warnings once the history is written. */
    ondone: (saved: Output<null>) => void;
    /** Reads the file again after a refused save: its new form, `null` when it cannot be read. */
    onrefresh: () => Promise<Form | null>;
    onclose: () => void;
  }

  let { input, history, hash, table, author, lang, ondone, onrefresh, onclose }: Props = $props();

  /** The usual name of each key, for a table without its own header text. */
  const COLUMN_LABELS: Record<HistoryColumn, MessageKey> = {
    version: "advanced.columnVersion",
    date: "advanced.columnDate",
    author: "advanced.columnAuthor",
    changes: "advanced.columnChanges",
  };

  let open = $state(true);
  // svelte-ignore state_referenced_locally
  let rows = $state(historyRows(history));
  /** The text the rows were read from. */
  // svelte-ignore state_referenced_locally
  let from = $state(hash);
  let busy = $state(false);
  let failure = $state<string | null>(null);

  const columns = $derived(historyColumns(table));
  const invalid = $derived(rowsWithoutVersion(rows));

  /** The header of a column: the template's own text, else the usual name of the key. */
  function header(column: HistoryColumn): string {
    const index = table?.columns.indexOf(column) ?? -1;
    return (index >= 0 ? table?.header[index]?.trim() : "") || t(COLUMN_LABELS[column]);
  }

  function add() {
    const now = new Date();
    rows = [...rows, newRow(isoDay(now.getFullYear(), now.getMonth(), now.getDate()), author)];
  }

  async function save() {
    busy = true;
    failure = null;
    try {
      const saved = await documentsApi.editDocument(input, { history: historyEntries(rows, columns), expected: from });
      open = false;
      ondone(saved);
    } catch (e) {
      failure = t("error.prefix", { message: resultsApi.commandError(e).message });
      // A file changed since the window opened: its history replaces the rows (ENC-06).
      ({ rows, from } = afterRefusal(rows, from, await onrefresh()));
    } finally {
      busy = false;
    }
  }
</script>

<Modal bind:open title={t("history.title")} subtitle={fileName(input)} width="large" {onclose}>
  {#if rows.length === 0}
    <p class="muted">{t("history.empty")}</p>
  {:else}
    <table>
      <thead>
        <tr>
          {#each columns as column (column)}<th class="col-{column}">{header(column)}</th>{/each}
          <th class="col-actions"><span class="sr-only">{t("history.actions")}</span></th>
        </tr>
      </thead>
      <tbody>
        {#each rows as row, index (index)}
          {@const number = index + 1}
          <tr>
            {#each columns as column (column)}
              {@const label = t("history.cell", { column: header(column), row: number })}
              <td>
                {#if column === "date"}
                  <div class="date">
                    <input type="text" aria-label={label} bind:value={row.date} />
                    <DatePicker value={row.date} {lang} onpick={(day) => (row.date = day)} label={t("form.pickDate")} />
                  </div>
                {:else}
                  <input
                    type="text"
                    aria-label={label}
                    aria-invalid={column === "version" && invalid.includes(index)}
                    bind:value={row[column]}
                  />
                {/if}
              </td>
            {/each}
            <td class="col-actions">
              <span class="up">
                <IconButton
                  icon="chevron"
                  size="small"
                  label={t("history.up", { row: number })}
                  disabled={index === 0}
                  onclick={() => (rows = moveTag(rows, index, index - 1))}
                />
              </span>
              <IconButton
                icon="chevron"
                size="small"
                label={t("history.down", { row: number })}
                disabled={index === rows.length - 1}
                onclick={() => (rows = moveTag(rows, index, index + 1))}
              />
              <IconButton
                icon="trash"
                size="small"
                label={t("history.remove", { row: number })}
                onclick={() => (rows = removeTag(rows, index))}
              />
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
  <div class="add">
    <Button size="small" onclick={add}><Icon name="plus" size={12} />{t("history.add")}</Button>
  </div>
  <p class="muted small">{t("history.note")}</p>
  {#if invalid.length > 0}<p class="failure">{t("history.needsVersion")}</p>{/if}
  {#if failure}<p class="failure" role="alert">{failure}</p>{/if}

  {#snippet footer()}
    <Button onclick={() => (open = false)}>{t("dialog.cancel")}</Button>
    <Button variant="primary" disabled={busy || invalid.length > 0} onclick={save}>{t("history.save")}</Button>
  {/snippet}
</Modal>

<style>
  table {
    width: 100%;
    border-collapse: collapse;
    table-layout: fixed;
  }

  th {
    padding: 0 6px 6px 0;
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    letter-spacing: 0.1em;
    text-align: left;
    text-transform: uppercase;
  }

  td {
    padding: 3px 6px 3px 0;
    vertical-align: middle;
  }

  .col-version {
    width: 92px;
  }

  .col-date {
    width: 180px;
  }

  .col-author {
    width: 170px;
  }

  .col-actions {
    width: 72px;
    padding-right: 0;
    white-space: nowrap;
  }

  input {
    width: 100%;
    min-width: 0;
  }

  .date {
    display: flex;
    gap: 4px;
  }

  .up :global(svg) {
    transform: rotate(180deg);
  }

  .add {
    display: flex;
  }

  .muted {
    margin: 0;
    color: var(--muted);
  }

  .small {
    font-size: 12.5px;
  }

  .failure {
    margin: 0;
    color: var(--err);
    font-size: 12.5px;
  }
</style>
