<!-- The window shown when an output exists and the Settings rule is "Ask" (08-01, D17):
     keep both (the new file gets a number) or replace, "Do the same for the PDF" when the
     PDF exists too (else the window asks again for it), and "Don't ask again". -->
<script lang="ts">
  import type { ExistingOutput } from "$lib/api";
  import { type ExistingAnswer, type ExistingChoice, fileName, folderOf } from "$lib/convert";
  import { t } from "$lib/i18n/current.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Modal from "$lib/ui/Modal.svelte";

  interface Props {
    /** The document and the PDF that exist. */
    existing: { document?: ExistingOutput; pdf?: ExistingOutput };
    /** The names keeping both gives them. */
    kept: { document?: string; pdf?: string };
    /** The answer, or `null` when the user cancels. */
    onanswer: (answer: ExistingAnswer | null) => void;
  }

  let { existing, kept, onanswer }: Props = $props();

  let open = $state(true);
  // svelte-ignore state_referenced_locally
  let step = $state<"document" | "pdf">(existing.document ? "document" : "pdf");
  let choices = $state<Record<"document" | "pdf", ExistingChoice>>({ document: "keep_both", pdf: "keep_both" });
  let samePdf = $state(true);
  let remember = $state(false);
  let answered = false;

  const file = $derived(existing[step] as ExistingOutput);
  const askPdfToo = $derived(step === "document" && existing.pdf !== undefined);
  const subtitle = $derived(
    [fileName(folderOf(file.path)), file.modified === null ? null : modifiedText(file.modified)]
      .filter(Boolean)
      .join(" · "),
  );

  /** "modified today at 14:32", or on another day with its date. */
  function modifiedText(ms: number): string {
    const date = new Date(ms);
    const locale = document.documentElement.lang || undefined;
    const time = date.toLocaleTimeString(locale, { hour: "2-digit", minute: "2-digit" });
    if (date.toDateString() === new Date().toDateString()) return t("work.modifiedToday", { time });
    return t("work.modifiedOn", { date: date.toLocaleDateString(locale), time });
  }

  function next() {
    if (askPdfToo && !samePdf) {
      step = "pdf";
      return;
    }
    const pdf = existing.pdf ? (existing.document && samePdf ? choices.document : choices.pdf) : undefined;
    finish({ document: existing.document ? choices.document : undefined, pdf, remember });
  }

  function finish(answer: ExistingAnswer | null) {
    if (answered) return;
    answered = true;
    open = false;
    onanswer(answer);
  }
</script>

<Modal bind:open title={t("work.existsTitle", { name: fileName(file.path) })} {subtitle} onclose={() => finish(null)}>
  <div class="choices" role="radiogroup" aria-label={t("work.existsTitle", { name: fileName(file.path) })}>
    <label class="choice" class:on={choices[step] === "keep_both"}>
      <input type="radio" name="existing-{step}" value="keep_both" bind:group={choices[step]} />
      <span>
        <b>{t("work.keepBoth")}</b>
        {#if kept[step]}
          <small>{t("work.keepBothName")} <span class="mono">{kept[step]}</span></small>
        {/if}
      </span>
    </label>
    <label class="choice" class:on={choices[step] === "replace"}>
      <input type="radio" name="existing-{step}" value="replace" bind:group={choices[step]} />
      <span><b>{t("work.replaceExisting")}</b></span>
    </label>
  </div>
  {#if askPdfToo}
    <label class="check">
      <input type="checkbox" bind:checked={samePdf} />
      {t("work.samePdf")}
    </label>
  {/if}
  <label class="check">
    <input type="checkbox" bind:checked={remember} />
    <span>
      {t("work.dontAsk")}
      <small>{t("work.dontAskHint")}</small>
    </span>
  </label>
  {#snippet footer()}
    <Button onclick={() => finish(null)}>{t("dialog.cancel")}</Button>
    <Button variant="primary" onclick={next}>{t("work.continue")}</Button>
  {/snippet}
</Modal>

<style>
  .choices {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .choice {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 9px 12px;
    border-radius: var(--radius);
    box-shadow: inset 0 0 0 1px var(--fld-edge);
    cursor: pointer;
  }

  .choice.on {
    box-shadow: inset 0 0 0 1.5px var(--jade);
  }

  .choice input {
    margin-top: 3px;
  }

  .choice span,
  .check span {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  b {
    font-size: 13px;
    font-weight: 600;
  }

  small {
    color: var(--muted);
    font-size: 11.5px;
  }

  .mono {
    color: var(--ink);
    font-family: var(--font-mono);
    font-size: 11px;
  }

  .check {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    font-size: 13px;
    cursor: pointer;
  }

  .check input {
    margin-top: 2px;
  }
</style>
