<!-- Settings › Profiles and fields: what a field is, what Formwork does by itself (it marks
     its own copy of the template and keeps the user's file), how to mark a field in Word or
     in LibreOffice (the text {{formwork:<key>}}, or a tagged control), where the body starts
     and how keys are written, with examples to copy. One card per row, its text in two
     columns from the standard layout up.
     The profile pages link to its anchors (`help.svelte.ts`). It only shows and copies
     text, and links to no web page. -->
<script lang="ts">
  import { t } from "#lib/i18n/current.svelte.ts";
  import Card from "#lib/ui/Card.svelte";
  import CopyBlock from "./CopyBlock.svelte";
  import { anchorId } from "./help.svelte";

  /** The examples to copy: they are the same in every language. */
  const TAG = "formwork:version";
  const TEXT = "{{formwork:version}}";
  const BODY = "{{body}}";
  const BODY_TAG = "formwork:body";
  const TITLE_TAG = "formwork:title";

  const WORD_STEPS = [
    "settings.fieldsWordStep1",
    "settings.fieldsWordStep2",
    "settings.fieldsWordStep3",
    "settings.fieldsWordStep4",
  ] as const;
</script>

<div class="help">
  <Card title={t("settings.fieldsWhatHeading")}>
    <div class="prose">
      <p>{t("settings.fieldsWhat")}</p>
      <p>{t("settings.fieldsWhatProfile")}</p>
    </div>
  </Card>
</div>

<div id={anchorId("fields", "auto")} class="anchor help" tabindex="-1">
  <Card title={t("settings.fieldsAutoHeading")}>
    <div class="prose">
      <p>{t("settings.fieldsAutoFind")}</p>
      <p>{t("settings.fieldsAutoMark")}</p>
      <p>{t("settings.fieldsAutoOriginal")}</p>
      <p>{t("settings.fieldsAutoFollow")}</p>
      <p>{t("settings.fieldsAutoReplace")}</p>
      <p class="muted">{t("settings.fieldsAutoOlder")}</p>
    </div>
  </Card>
</div>

<div id={anchorId("fields", "mark-word")} class="anchor help" tabindex="-1">
  <Card title={t("settings.fieldsWordHeading")}>
    <p class="lead">{t("settings.fieldsWordIntro")}</p>
    <ol class="steps">
      {#each WORD_STEPS as step, index (step)}
        <li>
          <span class="number" aria-hidden="true">{index + 1}</span>
          <div class="step">
            <p>{t(step, { tag: TAG })}</p>
            {#if step === "settings.fieldsWordStep3"}
              <div class="example"><CopyBlock text={TAG} label={t("settings.fieldsTagLabel")} /></div>
            {/if}
          </div>
        </li>
      {/each}
    </ol>
    <p class="more hint">{t("settings.fieldsWordRead")}</p>
  </Card>
</div>

<div id={anchorId("fields", "mark-libreoffice")} class="anchor help" tabindex="-1">
  <Card title={t("settings.fieldsLibreHeading")}>
    <div class="pair">
      <div>
        <p>{t("settings.fieldsLibreIntro")}</p>
        <div class="example"><CopyBlock text={TEXT} label={t("settings.fieldsTextLabel")} /></div>
        <p class="hint">{t("settings.fieldsLibreExample", { example: TEXT })}</p>
        <p class="then">{t("settings.fieldsLibreSave", { example: TEXT })}</p>
      </div>
      <div>
        <p>{t("settings.fieldsLibreControl", { tag: TAG })}</p>
        <p class="muted">{t("settings.fieldsLibreControls")}</p>
      </div>
    </div>
  </Card>
</div>

<div class="help">
  <Card title={t("settings.fieldsMoreHeading")}>
    <div class="pair ruled">
      <section>
        <h3>{t("settings.fieldsBodyHeading")}</h3>
        <p>{t("settings.fieldsBody", { marker: BODY, tag: BODY_TAG })}</p>
        <div class="example"><CopyBlock text={BODY} label={t("settings.fieldsBodyLabel")} /></div>
      </section>
      <section>
        <h3>{t("settings.fieldsKeysHeading")}</h3>
        <p>{t("settings.fieldsKeys")}</p>
        <p>{t("settings.fieldsKeysSame", { tag: TITLE_TAG })}</p>
      </section>
    </div>
  </Card>
</div>

<style>
  /* Text at about 80 characters a line: a paragraph is never split between columns. */
  p {
    margin: 0 0 8px;
    font-size: 13px;
    line-height: 1.5;
    break-inside: avoid;
  }

  p:last-child {
    margin-bottom: 0;
  }

  .muted {
    font-size: 12px;
  }

  .hint {
    color: var(--muted);
    font-size: 12px;
    line-height: 1.45;
  }

  /* The text of a card in two balanced columns, read down then across. */
  .prose {
    columns: 2;
    column-gap: 36px;
  }

  /* Two blocks side by side, e.g. LibreOffice's two ways to mark a field. */
  .pair {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px 36px;
  }

  /* An example to copy: one width for all, so every Copy button falls at one offset. */
  .example {
    width: min(100%, 320px);
    margin: 2px 0 10px;
  }

  .example:last-child {
    margin-bottom: 0;
  }

  /* The text that follows an example's caption. */
  .hint + .then {
    margin-top: 10px;
  }

  .lead {
    margin-bottom: 14px;
  }

  /* An anchor the profile pages link to: it takes the focus without a ring. */
  .anchor {
    min-width: 0;
    scroll-margin-top: 12px;
  }

  .anchor:focus {
    outline: none;
  }

  /* The steps run down the first column, then the second (1 2 | 3 4), so no step has to
     line up with its neighbour. */
  .steps {
    columns: 2;
    column-gap: 36px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .steps li {
    display: flex;
    gap: 10px;
    min-width: 0;
    margin-bottom: 14px;
    break-inside: avoid;
  }

  .steps li:last-child {
    margin-bottom: 0;
  }

  .number {
    display: grid;
    flex: none;
    place-items: center;
    width: 22px;
    height: 22px;
    border-radius: 50%;
    background: var(--jade-tint);
    box-shadow: inset 0 0 0 1px var(--jade-edge);
    color: var(--title);
    font-size: 12px;
    font-weight: 600;
  }

  .step {
    flex: 1;
    min-width: 0;
  }

  .step p {
    margin-top: 1px;
  }

  .more {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--rule);
  }

  h3 {
    margin: 0 0 3px;
    color: var(--head);
    font-size: 13.5px;
    font-weight: 600;
  }

  /* Compact layout: one column; two topics one under the other get a rule between them. */
  @media (max-width: 1099.98px) {
    .prose,
    .steps {
      columns: 1;
    }

    .pair {
      grid-template-columns: minmax(0, 1fr);
    }

    .ruled > section + section {
      padding-top: 12px;
      border-top: 1px solid var(--rule);
    }
  }
</style>
