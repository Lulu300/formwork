<!-- A text to paste elsewhere, e.g. a command or a block of settings: shown in monospace,
     with a button of one size at the top right that copies it as is. A command wraps only
     between its arguments; any other text (a path, JSON, TOML) never wraps and scrolls
     instead. Copying only fills the clipboard. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import { CopyFeedback } from "$lib/ui/copy.svelte";
  import { commandArgs } from "./agents";

  interface Props {
    text: string;
    /** What the text is, for the copy button of a screen reader, e.g. the command. */
    label: string;
    /** `command`: a shell command, wrapped between arguments; `block` (the default): kept as written. */
    kind?: "command" | "block";
  }

  let { text, label, kind = "block" }: Props = $props();

  const feedback = new CopyFeedback();
</script>

<div class="block">
  {#if kind === "command"}
    <pre class="command">{#each commandArgs(text) as arg, index (index)}{index ? " " : ""}<span>{arg}</span>{/each}</pre>
  {:else}
    <pre>{text}</pre>
  {/if}
  <button type="button" class="copy" aria-label={t("settings.cliCopyLabel", { what: label })} onclick={() => feedback.copyText(text)}>
    {t(feedback.copied ? "settings.cliCopied" : "settings.cliCopy")}
  </button>
  <span class="sr-only" role="status">{feedback.copied ? t("settings.cliCopiedStatus", { what: label }) : ""}</span>
</div>

<style>
  /* `position` keeps the screen reader's status inside the block (FIX-29 S1). */
  .block {
    position: relative;
    display: flex;
    align-items: flex-start;
    gap: 10px;
    min-width: 0;
    padding: 6px 6px 6px 12px;
    border: 1px solid var(--rule);
    border-radius: 7px;
    background: var(--fill);
  }

  pre {
    flex: 1;
    min-width: 0;
    margin: 0;
    padding: 4px 0;
    overflow-x: auto;
    color: var(--ink);
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.45;
    white-space: pre;
    user-select: text;
    -webkit-user-select: text;
  }

  /* A command breaks only between arguments, the next lines indented by two characters. */
  .command {
    padding-left: 2ch;
    text-indent: -2ch;
    white-space: normal;
  }

  .command span {
    white-space: nowrap;
  }

  /* One width for every button, whichever word it shows ("Copier", "Copié", "Copied"). */
  .copy {
    flex: none;
    width: 64px;
    height: 24px;
    padding: 0;
    border: 1px solid var(--line-in);
    border-radius: 6px;
    background: var(--card);
    color: var(--link);
    font-size: 11.5px;
    font-weight: 600;
    cursor: pointer;
  }

  .copy:hover {
    border-color: var(--line-hover);
    background: var(--hover);
  }
</style>
