<!-- Step 4: the output type and where the file goes. -->
<script lang="ts">
  import { type Format, fileName, folderOf } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";

  interface Props {
    input: string;
    format: Format;
    /** The output chosen with the save dialog; `null` for the default next to the input. */
    output: string | null;
    /** The path the conversion will write, once known. */
    planned: string | null;
    onchange: () => void;
    onreset: () => void;
  }

  let { input, format, output, planned, onchange, onreset }: Props = $props();

  const where = $derived(
    output ??
      (planned
        ? t("output.planned", { name: fileName(planned), folder: folderOf(planned) })
        : t(format === "docx" ? "output.defaultDocx" : "output.defaultMd", {
            folder: folderOf(input),
          })),
  );
</script>

<section aria-labelledby="output-heading">
  <h2 id="output-heading">{t("output.heading")}</h2>
  <p class="type">{t(format === "docx" ? "output.docx" : "output.md")}</p>
  <p class="path" id="output-path">{where}</p>
  <div class="row">
    <button type="button" onclick={onchange} aria-describedby="output-path">
      {t("output.change")}
    </button>
    {#if output}
      <button type="button" onclick={onreset}>{t("output.reset")}</button>
    {/if}
  </div>
</section>

<style>
  p {
    margin: 0 0 0.5rem;
  }

  .type {
    font-weight: 600;
  }

  .path {
    color: var(--muted);
    overflow-wrap: anywhere;
  }

  .row {
    display: flex;
    gap: 0.5rem;
  }
</style>
