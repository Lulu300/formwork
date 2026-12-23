<!-- The window shown when an output exists and the Settings rule is "Ask" (08-01):
     keep both (the new file gets a number) or replace, "Do the same for the PDF" when the
     PDF exists too (else the window asks again for it), and "Don't ask again". -->
<script lang="ts">
  import type { ExistingOutput } from "#lib/api/convert.ts";
  import { type ExistingAnswer, type ExistingState, existingAnswer } from "../conversion-result";
  import { fileName, folderOf } from "../convert";
  import { t } from "#lib/i18n/current.svelte.ts";
  import Button from "#lib/ui/Button.svelte";
  import Modal from "#lib/ui/Modal.svelte";
  import { middleEllipsis } from "#lib/ui/text.ts";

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
  let held = $state<ExistingState>({
    choices: { document: "keep_both", pdf: "keep_both" },
    samePdf: true,
    rememberedOn: null,
  });
  let answered = false;

  const file = $derived(existing[step] as ExistingOutput);
  const askPdfToo = $derived(step === "document" && existing.pdf !== undefined);
  const title = $derived(t("work.existsTitle", { name: fileName(file.path) }));
  /** The title with a long file name cut in the middle, so that it fits on two lines. */
  const shortTitle = $derived(t("work.existsTitle", { name: middleEllipsis(fileName(file.path), 48) }));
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
    if (askPdfToo && !held.samePdf) {
      step = "pdf";
      return;
    }
    finish(existingAnswer(existing, held));
  }

  function finish(answer: ExistingAnswer | null) {
    if (answered) return;
    answered = true;
    open = false;
    onanswer(answer);
  }
</script>

<Modal bind:open title={shortTitle} fullTitle={title} {subtitle} onclose={() => finish(null)}>
  <div class="choices" role="radiogroup" aria-label={title}>
    <label class="choice" class:on={held.choices[step] === "keep_both"}>
      <input type="radio" name="existing-{step}" value="keep_both" bind:group={held.choices[step]} />
      <span>
        <b>{t("work.keepBoth")}</b>
        {#if kept[step]}
          <small>{t("work.keepBothName")} <span class="mono">{kept[step]}</span></small>
        {/if}
      </span>
    </label>
    <label class="choice" class:on={held.choices[step] === "replace"}>
      <input type="radio" name="existing-{step}" value="replace" bind:group={held.choices[step]} />
      <span><b>{t("work.replaceExisting")}</b></span>
    </label>
  </div>
  {#if askPdfToo}
    <label class="check">
      <input type="checkbox" bind:checked={held.samePdf} />
      {t("work.samePdf")}
    </label>
  {/if}
  <label class="check">
    <input
      type="checkbox"
      checked={held.rememberedOn !== null}
      onchange={(event) => (held.rememberedOn = event.currentTarget.checked ? step : null)}
    />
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
