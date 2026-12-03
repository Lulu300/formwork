<!-- A text to paste elsewhere, e.g. a command or a block of settings: shown in monospace,
     wrapped to the card, with a button that copies it. Copying only fills the clipboard. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";

  interface Props {
    text: string;
    /** What the text is, for the copy button of a screen reader, e.g. the command. */
    label: string;
  }

  let { text, label }: Props = $props();

  let copied = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function copy() {
    copied = await navigator.clipboard.writeText(text).then(
      () => true,
      () => false,
    );
    clearTimeout(timer);
    timer = setTimeout(() => (copied = false), 2000);
  }
</script>

<div class="block">
  <pre>{text}</pre>
  <button type="button" class="copy" aria-label={t("settings.cliCopyLabel", { what: label })} onclick={copy}>
    {t(copied ? "settings.cliCopied" : "settings.cliCopy")}
  </button>
  <span class="sr-only" role="status">{copied ? t("settings.cliCopiedStatus", { what: label }) : ""}</span>
</div>

<style>
  /* `position` keeps the screen reader's status inside the block (FIX-29 S1). */
  .block {
    position: relative;
    display: flex;
    align-items: flex-start;
    gap: 8px;
    min-width: 0;
    padding: 6px 6px 6px 10px;
    border: 1px solid var(--rule);
    border-radius: 7px;
    background: var(--fill);
  }

  pre {
    flex: 1;
    min-width: 0;
    margin: 0;
    padding: 4px 0;
    color: var(--ink);
    font-family: var(--font-mono);
    font-size: 12px;
    line-height: 1.45;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
    -webkit-user-select: text;
  }

  .copy {
    flex: none;
    min-width: 62px;
    height: 24px;
    padding: 0 8px;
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
