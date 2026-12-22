<!-- "Info" of the work screen (WP-187b): what `formwork info` prints for the open file,
     read without converting it: title, author, date, version, the profile it names, its
     language and where that comes from, then every front matter key that holds a text. -->
<script lang="ts">
  import type * as api from "$lib/api/home";
  import { fileName } from "$lib/convert";
  import { languageSource } from "$lib/document-tools";
  import { fieldLabel, t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Modal from "$lib/ui/Modal.svelte";

  interface Props {
    /** The open file. */
    input: string;
    summary: api.DocumentSummary;
    onclose: () => void;
  }

  let { input, summary, onclose }: Props = $props();

  let open = $state(true);

  /** The lines of the summary, in the order `formwork info` prints them; empty ones left out. */
  const lines = $derived(
    [
      [fieldLabel("title"), summary.title],
      [fieldLabel("author"), summary.author.join(", ")],
      [fieldLabel("date"), summary.date],
      [fieldLabel("version"), summary.version],
      [t("info.profile"), summary.profile],
      [fieldLabel("lang"), summary.lang ? `${summary.lang.lang} (${t(languageSource(summary.lang.source))})` : null],
    ].filter((line): line is [string, string] => Boolean(line[1])),
  );
  const fields = $derived(Object.entries(summary.fields));
</script>

<Modal bind:open title={t("info.title")} subtitle={fileName(input)} width="wide" {onclose}>
  {#if lines.length === 0 && fields.length === 0}
    <p class="muted">{t("info.empty")}</p>
  {:else}
    <dl>
      {#each lines as [label, value] (label)}
        <dt>{label}</dt>
        <dd>{value}</dd>
      {/each}
    </dl>
  {/if}
  {#if fields.length > 0}
    <p class="caption">{t("info.fields")}</p>
    <dl class="keys">
      {#each fields as [key, value] (key)}
        <dt class="mono">{key}</dt>
        <dd>{value}</dd>
      {/each}
    </dl>
  {/if}

  {#snippet footer()}
    <Button variant="primary" onclick={() => (open = false)}>{t("dialog.close")}</Button>
  {/snippet}
</Modal>

<style>
  dl {
    display: grid;
    grid-template-columns: max-content minmax(0, 1fr);
    gap: 6px 16px;
    margin: 0;
    font-size: 13px;
  }

  dt {
    color: var(--muted);
  }

  dd {
    margin: 0;
    overflow-wrap: anywhere;
    white-space: pre-line;
  }

  .mono {
    font-family: var(--font-mono);
    font-size: 12px;
  }

  .caption {
    margin: 8px 0 0;
    color: var(--muted);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .muted {
    margin: 0;
    color: var(--muted);
  }
</style>
