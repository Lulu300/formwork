<!-- What a library, the OS or an engine reported, kept as it is: a folded "Technical
     detail" block, apart from the sentence in the UI language (SPEC §11), that opens to
     its full text. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";

  interface Props {
    detail: string;
  }

  let { detail }: Props = $props();
</script>

<details>
  <summary>{t("preview.details")}</summary>
  <pre>{detail}</pre>
</details>

<style>
  details {
    padding: 7px 12px;
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 1px var(--rule);
    font-size: 12.5px;
  }

  summary {
    cursor: pointer;
  }

  /* Its full text: the window scrolls, not a small box inside it (D15). */
  pre {
    margin: 8px 0 2px;
    font-family: var(--font-mono);
    font-size: 11px;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    user-select: text;
  }
</style>
