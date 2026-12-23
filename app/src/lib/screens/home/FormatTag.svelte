<!-- The format of a file as a small mono tag: MD in jade, DOCX and PDF in grey. -->
<script lang="ts">
  import type { Format } from "#lib/convert.ts";

  interface Props {
    format: Format;
  }

  let { format }: Props = $props();
</script>

<span class="tag mono" class:md={format === "md"} aria-hidden="true">{format.toUpperCase()}</span>

<style>
  .tag {
    display: inline-grid;
    flex: none;
    place-items: center;
    height: 18px;
    padding: 0 5px;
    border-radius: 4px;
    box-shadow: inset 0 0 0 1px var(--line-in);
    color: var(--muted);
    font-size: 9px;
    font-weight: 600;
    letter-spacing: 0.03em;
  }

  .md {
    box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--jade) 50%, transparent);
    color: var(--jade);
  }
</style>
