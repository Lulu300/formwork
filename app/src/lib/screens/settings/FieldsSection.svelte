<!-- Settings › Profiles and fields: what a field is, what Formwork does by itself (it marks
     its own copy of the template and keeps the user's file), how to mark a field in Word or
     in LibreOffice (the text {{formwork:<key>}}, or a tagged control), where the body starts and how keys are written, with examples to copy.
     The profile pages link to its anchors (`help.svelte.ts`). It only shows and copies
     text, and links to no web page. -->
<script lang="ts">
  import { t } from "$lib/i18n/current.svelte";
  import Card from "$lib/ui/Card.svelte";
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

<Card title={t("settings.fieldsWhatHeading")}>
  <div class="text">
    <p>{t("settings.fieldsWhat")}</p>
    <p>{t("settings.fieldsWhatProfile")}</p>
  </div>
</Card>

<div id={anchorId("fields", "auto")} class="anchor" tabindex="-1">
  <Card title={t("settings.fieldsAutoHeading")}>
    <div class="text">
      <p>{t("settings.fieldsAutoFind")}</p>
      <p>{t("settings.fieldsAutoMark")}</p>
      <p>{t("settings.fieldsAutoOriginal")}</p>
      <p>{t("settings.fieldsAutoFollow")}</p>
      <p>{t("settings.fieldsAutoReplace")}</p>
      <p class="muted">{t("settings.fieldsAutoOlder")}</p>
    </div>
  </Card>
</div>

<div id={anchorId("fields", "mark-word")} class="anchor full" tabindex="-1">
  <Card title={t("settings.fieldsWordHeading")}>
    <p class="hint">{t("settings.fieldsWordIntro")}</p>
    <ol class="steps">
      {#each WORD_STEPS as step, index (step)}
        <li>
          <span class="number" aria-hidden="true">{index + 1}</span>
          <div class="step">
            <p>{t(step, { tag: TAG })}</p>
            {#if step === "settings.fieldsWordStep3"}
              <CopyBlock text={TAG} label={t("settings.fieldsTagLabel")} />
            {/if}
          </div>
        </li>
      {/each}
    </ol>
    <p class="more hint">{t("settings.fieldsWordRead")}</p>
  </Card>
</div>

<div id={anchorId("fields", "mark-libreoffice")} class="anchor" tabindex="-1">
  <Card title={t("settings.fieldsLibreHeading")}>
    <div class="text">
      <p>{t("settings.fieldsLibreIntro")}</p>
      <CopyBlock text={TEXT} label={t("settings.fieldsTextLabel")} />
      <p class="hint example">{t("settings.fieldsLibreExample", { example: TEXT })}</p>
      <p>{t("settings.fieldsLibreSave", { example: TEXT })}</p>
      <p>{t("settings.fieldsLibreControl", { tag: TAG })}</p>
      <p class="muted">{t("settings.fieldsLibreControls")}</p>
    </div>
  </Card>
</div>

<Card title={t("settings.fieldsMoreHeading")}>
  <section>
    <h3>{t("settings.fieldsBodyHeading")}</h3>
    <p>{t("settings.fieldsBody", { marker: BODY, tag: BODY_TAG })}</p>
    <CopyBlock text={BODY} label={t("settings.fieldsBodyLabel")} />
  </section>
  <section>
    <h3>{t("settings.fieldsKeysHeading")}</h3>
    <p>{t("settings.fieldsKeys")}</p>
    <p>{t("settings.fieldsKeysSame", { tag: TITLE_TAG })}</p>
  </section>
</Card>

<style>
  p {
    margin: 0 0 8px;
    font-size: 13px;
    line-height: 1.5;
  }

  .text p:last-child,
  section p:last-child {
    margin-bottom: 0;
  }

  .muted {
    font-size: 12px;
  }

  .hint {
    color: var(--muted);
    font-size: 12px;
    line-height: 1.4;
  }

  .example {
    margin-top: 6px;
  }

  /* An anchor the profile pages link to: it takes the focus without a ring. */
  .anchor {
    min-width: 0;
    scroll-margin-top: 12px;
  }

  .anchor:focus {
    outline: none;
  }

  /* Two steps a row, one below the large layout. */
  .steps {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px 16px;
    margin: 4px 0 0;
    padding: 0;
    list-style: none;
  }

  .steps li {
    display: flex;
    gap: 10px;
    min-width: 0;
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
    margin-bottom: 6px;
  }

  .more {
    margin: 14px 0 0;
    padding-top: 12px;
    border-top: 1px solid var(--rule);
  }

  section + section {
    margin-top: 14px;
    padding-top: 12px;
    border-top: 1px solid var(--rule);
  }

  h3 {
    margin: 0 0 4px;
    color: var(--head);
    font-size: 13px;
    font-weight: 600;
  }

  section p {
    margin-bottom: 6px;
  }

  @media (max-width: 1099.98px) {
    .steps {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
