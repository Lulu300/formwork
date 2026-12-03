<!-- The Convert tab (SPEC §14): before a file, the home page; then the profile picker
     (D19); then the work screen (03-01 to 03-03, D22): 01 File and 02 Profile, 03 Document
     fields, 04 Output with Convert and the result, and the way back to the home page. -->
<script lang="ts">
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open } from "@tauri-apps/plugin-dialog";
  import { onMount, untrack } from "svelte";

  import * as api from "$lib/api";
  import ExistingDialog from "$lib/components/ExistingDialog.svelte";
  import FieldsSection from "$lib/components/FieldsSection.svelte";
  import FileSection from "$lib/components/FileSection.svelte";
  import OutputSection from "$lib/components/OutputSection.svelte";
  import ProfileSection from "$lib/components/ProfileSection.svelte";
  import ResultSection from "$lib/components/ResultSection.svelte";
  import {
    type ExistingAnswer,
    INPUT_EXTENSIONS,
    type Outcome,
    type Outputs,
    conversionSteps,
    existingByKind,
    fileName,
    folderOf,
    folderOutputDir,
    formValues,
    inputFormat,
    missingFields,
    newestOnly,
    outcomeOf,
    outputFormat,
    outputFormats,
    outputTarget,
    outputsFrom,
    pdfFailure,
    profileStamp,
    rerunFolder,
    resultFiles,
    switchValues,
    toggleOutput,
    withPdf,
  } from "$lib/convert";
  import { fieldLabel, t } from "$lib/i18n/current.svelte";
  import { nav } from "$lib/nav.svelte";
  import { closePdfFailure, showPdfFailure, updatePdfFailure } from "$lib/pdf-failure.svelte";
  import { fileStem } from "$lib/profiles";
  import { findProfile, profileList } from "$lib/profiles.svelte";
  import Home from "$lib/screens/home/Home.svelte";
  import ProfilePicker from "$lib/screens/picker/ProfilePicker.svelte";
  import { preselect } from "$lib/screens/picker/picker";
  import { newMarkdownDocument } from "$lib/screens/profiles/actions";
  import PreviewWindow from "$lib/screens/profiles/PreviewWindow.svelte";
  import { appSettings, changeSettings } from "$lib/settings.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { windowOpen } from "$lib/ui/Modal.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";
  import {
    changeProfile,
    closeFile,
    closePicker,
    openFile,
    pickerHooks,
    revealLabel,
    useProfile,
    useVariant,
    work,
  } from "$lib/work.svelte";

  interface Props {
    /** The screen is the one shown. */
    active: boolean;
  }

  let { active }: Props = $props();

  const settings = $derived(appSettings.settings);
  const session = $derived(work.session);
  const input = $derived(session?.file.path ?? null);
  const format = $derived(input ? inputFormat(input) : null);
  const family = $derived(session ? findProfile(session.profile.id) : undefined);
  /** Changes when the profile variant in use is saved, e.g. in the Profiles tab meanwhile. */
  const stamp = $derived(profileStamp(family, session?.profile.lang ?? ""));

  let form = $state<api.Form | null>(null);
  let values = $state<Record<string, string>>({});
  let writeBack = $state(true);
  let outputs = $state<Outputs>({ document: true, pdf: false });
  /** The folder chosen with "Modify…" for this file; `null` for the Settings one. */
  let chosenFolder = $state<string | null>(null);
  /** The files the conversion will write. */
  let planned = $state<string[]>([]);
  /** Goes up after each conversion: the files on disk changed, so the names may too. */
  let written = $state(0);
  /** A conversion runs: the file cannot change until it ends. */
  let busy = $state(false);
  /** The running conversion exports a PDF. */
  let exporting = $state(false);
  let retrying = $state(false);
  let loadError = $state<string | null>(null);
  let outcome = $state<Outcome | null>(null);
  /** The existing-file window, while it asks. */
  let asking = $state<{
    existing: ReturnType<typeof existingByKind>;
    kept: { document?: string; pdf?: string };
    resolve: (answer: ExistingAnswer | null) => void;
  } | null>(null);
  let zooming = $state(false);
  let feedback = $state<HTMLElement>();
  /** How the last conversion asked for its PDF: for "Retry the PDF". */
  let lastPdf: { onExisting: api.OnExisting; outputDir?: string } | null = null;
  /** Drops the forms of a profile or file that is no longer the chosen one. */
  const loads = newestOnly();
  let shownSession = 0;
  /** The last session whose "Convert again" ran. */
  let rerunDone = 0;

  /** The folder the outputs go to unless one is chosen here: the pinned folder's, else the Settings one. */
  const baseFolder = $derived(folderOutputDir(session?.file.folderOutput, settings.output_folder));
  const folder = $derived(chosenFolder ?? baseFolder ?? (input ? folderOf(input) : ""));
  const missing = $derived(form ? missingFields(form.fields, values) : []);
  const labels = $derived(
    Object.fromEntries(
      (form?.fields ?? []).map((field) => [
        field.key,
        family?.variants[session?.profile.lang ?? ""]?.fields[field.key]?.label || fieldLabel(field.key),
      ]),
    ),
  );
  /** The profile the picker shows first (D19): the file's, the folder's, else the default one. */
  const preselected = $derived.by(() => {
    const file = work.picking;
    if (!file) return null;
    const stated = file.detected && file.detected.source !== "guess" ? file.detected.lang : undefined;
    return preselect({
      named: file.named,
      namedLang: stated,
      folder: file.folderProfile,
      defaultProfile: settings.default_profile,
      available: profileList.profiles.map((profile) => profile.id),
    });
  });
  /** The profile the file names when it is not installed: the conversion uses another one. */
  const profileNotes = $derived(
    session?.file.named && !findProfile(session.file.named)
      ? [t("work.namedMissing", { id: session.file.named })]
      : [],
  );

  /** What Convert runs, without `allow_missing`. */
  const request = $derived<api.ConvertRequest | null>(
    session && input && format
      ? {
          input,
          to: outputFormats(format, outputs),
          pdf_engine: settings.pdf_engine ?? undefined,
          profile: session.profile.id,
          lang: session.profile.lang,
          values: format === "md" && form ? formValues(form.fields, values) : undefined,
          write_back: format === "md" && writeBack,
          on_existing: settings.on_existing,
          ...outputTarget(chosenFolder, baseFolder),
        }
      : null,
  );

  // A new file starts afresh; a new profile or variant, or the profile saved meanwhile,
  // reloads the form and keeps the values.
  $effect(() => {
    const current = work.session;
    void stamp;
    if (!current) return;
    untrack(() => {
      if (current.id !== shownSession) {
        shownSession = current.id;
        values = {};
        form = null;
        writeBack = true;
        outputs = outputsFrom(current.rerun?.formats ?? settings.default_formats);
        // "Convert again" keeps the folder of its last output, chosen only when it is not
        // where the outputs go anyway.
        chosenFolder = current.rerun
          ? rerunFolder(current.rerun.output, baseFolder ?? folderOf(current.file.path))
          : null;
        if (outcome?.status === "partial") closePdfFailure(outcome.result.value.output);
        outcome = null;
      }
      void loadForm(current.file.path, current.profile.id, current.profile.lang).then((loaded) => {
        // "Convert again" from the home page converts at once, unless a field is missing.
        if (loaded && current.rerun && current.id === shownSession && current.id !== rerunDone) {
          rerunDone = current.id;
          if (missing.length === 0 && !loadError) void convert();
        }
      });
    });
  });

  // The exact files the conversion will write, from the same rules as the conversion, read
  // again after each conversion and when the profile is saved; unknown while the input
  // cannot be read. A stale answer is ignored.
  $effect(() => {
    const current = request;
    void stamp;
    void written;
    if (!current) {
      planned = [];
      return;
    }
    let stale = false;
    api.outputPaths(current).then(
      (paths) => {
        if (!stale) planned = paths;
      },
      () => {
        if (!stale) planned = [];
      },
    );
    return () => {
      stale = true;
    };
  });

  onMount(() => {
    const unlisten = getCurrentWebview().onDragDropEvent(({ payload }) => {
      // The file cannot change while a conversion runs or a window is open; the Profiles tab
      // and the home page take their own drops.
      if (payload.type !== "drop" || busy || windowOpen() || nav.tab === "profiles" || work.stage === "home") {
        return;
      }
      if (payload.paths.length === 1) void openFile(payload.paths[0]);
      else showToast({ tone: "error", message: t("file.oneAtATime") });
    });
    return () => unlisten.then((stop) => stop());
  });

  /** The text shown for a failed command. */
  function describe(failure: unknown): string {
    return t("error.prefix", { message: api.commandError(failure).message });
  }

  /** Loads the form of a Markdown input; `false` when a newer load replaced this one. */
  async function loadForm(path: string, id: string, lang: string): Promise<boolean> {
    loadError = null;
    if (inputFormat(path) !== "md") {
      form = null;
      return true;
    }
    const fresh = loads.start();
    try {
      const loaded = await api.form(path, id, lang);
      if (!fresh()) return false;
      form = loaded;
      values = switchValues(loaded.fields, values);
    } catch (e) {
      if (!fresh()) return false;
      loadError = describe(e);
    }
    return true;
  }

  async function pickFile() {
    const path = await open({
      multiple: false,
      directory: false,
      filters: [{ name: t("file.filter"), extensions: INPUT_EXTENSIONS }],
    });
    if (path) await openFile(path);
  }

  async function pickFolder() {
    const picked = await open({ directory: true, multiple: false, defaultPath: folder || undefined });
    if (picked) chosenFolder = picked;
  }

  function toggle(box: keyof Outputs, checked: boolean) {
    outputs = toggleOutput(outputs, box, checked);
  }

  async function convert(allowMissing = false) {
    if (!request || busy) return;
    // Taken once: what changes on the screen meanwhile does not apply to this conversion.
    const asked: api.ConvertRequest = { ...request, allow_missing: allowMissing };
    outcome = null;
    busy = true;
    exporting = asked.to?.includes("pdf") ?? false;
    try {
      const result = await convertAsking(asked);
      if (result) {
        outcome = outcomeOf(asked.input, result);
        afterConversion(outcome);
      }
    } catch (e) {
      outcome = { status: "failed", message: describe(e) };
    } finally {
      busy = false;
      written += 1;
    }
  }

  /**
   * Converts `asked`. With the "Ask" rule, existing outputs are asked about first (08-01),
   * and different choices for the document and the PDF run as two steps. `null` when the
   * user cancels.
   */
  async function convertAsking(asked: api.ConvertRequest): Promise<api.Output<api.Converted> | null> {
    const policy = asked.on_existing ?? "fail";
    lastPdf = { onExisting: policy, outputDir: asked.output_dir };
    if (policy !== "fail") return api.convert(asked);
    const existing = await api.existingOutputs(asked);
    if (existing.length === 0) return api.convert(asked);
    const answer = await askExisting(asked, existingByKind(existing));
    if (!answer) return null;
    if (answer.remember) await changeSettings({ on_existing: answer.remember });
    const [first, pdfStep] = conversionSteps(asked.to ?? [], answer);
    lastPdf.onExisting = (pdfStep ?? first).on_existing;
    const document = await api.convert({ ...asked, to: first.to, on_existing: first.on_existing });
    if (!pdfStep) return document;
    return exportPdfOf(document, asked.input, pdfStep.on_existing);
  }

  /**
   * The PDF of a document just written, made apart: with its result, or with its failure.
   * The engine is the one of the settings now, e.g. LibreOffice chosen after Word failed.
   */
  async function exportPdfOf(
    document: api.Output<api.Converted>,
    from: string,
    onExisting: api.OnExisting,
  ): Promise<api.Output<api.Converted>> {
    // A Markdown input gives the DOCX the PDF comes from; a Word input is that DOCX.
    const markdown = inputFormat(from) === "md";
    const source = markdown ? document.value.output : from;
    const outputDir = markdown ? undefined : (lastPdf?.outputDir ?? folderOf(document.value.output));
    try {
      return withPdf(document, await api.exportPdf(source, settings.pdf_engine ?? undefined, onExisting, outputDir));
    } catch (e) {
      return withPdf(document, pdfFailure(api.commandError(e)));
    }
  }

  /** Shows the existing-file window and resolves with the answer, `null` when cancelled. */
  async function askExisting(
    asked: api.ConvertRequest,
    existing: ReturnType<typeof existingByKind>,
  ): Promise<ExistingAnswer | null> {
    const names = await api.outputPaths({ ...asked, on_existing: "keep_both" }).catch(() => []);
    const kept = {
      document: existing.document && names[0] ? fileName(names[0]) : undefined,
      pdf: existing.pdf && names.length > 0 ? fileName(names[names.length - 1]) : undefined,
    };
    return new Promise((resolve) => {
      asking = { existing, kept, resolve };
    });
  }

  /** Runs the Settings action once a conversion is done (D18 for a partial result). */
  function afterConversion(done: Outcome) {
    if (done.status === "partial") {
      showFailureOf(done);
      return;
    }
    if (done.status !== "done") return;
    const main = done.result.value.output;
    const action = settings.after_conversion;
    if (action === "open_file") void attempt(() => api.openPath(main));
    if (action === "open_folder") void attempt(() => api.revealPath(main));
    const seen = active && work.stage === "work" && action === "show_result";
    if (seen) feedback?.scrollIntoView({ block: "nearest" });
    else toastDone(done.input, done.result.value);
  }

  /** The message of a conversion done, with Open and Show in folder (08-03). */
  function toastDone(from: string, converted: api.Converted) {
    const formats = resultFiles(converted)
      .filter((file) => file.kind === "document" || file.kind === "pdf")
      .map((file) => (file.kind === "pdf" ? "PDF" : t(format === "md" ? "work.word" : "work.markdown")));
    const main = converted.output;
    showToast({
      message: t("work.converted", { name: fileStem(from) }),
      detail: `${formats.join(" · ")} · ${fileName(folderOf(main))}`,
      actions: [
        { label: t("convert.open"), run: () => void attempt(() => api.openPath(main)) },
        { label: revealLabel(), run: () => void attempt(() => api.revealPath(main)) },
      ],
    });
  }

  /**
   * Opens the window of a partial result's PDF failure (08-02), which the shell shows over
   * any tab; with `update`, only shows the new failure in it when it is open.
   */
  function showFailureOf(shown: Outcome, update = false) {
    if (shown.status !== "partial" || !shown.result.value.pdf_error) return;
    const { output: document, pdf_error: failure } = shown.result.value;
    const show = update ? updatePdfFailure : showPdfFailure;
    show({ input: shown.input, document, failure, retry: retryPdf });
  }

  async function retryPdf() {
    const shown = outcome;
    if (shown?.status !== "partial" || retrying) return;
    retrying = true;
    try {
      const result = await exportPdfOf(shown.result, shown.input, lastPdf?.onExisting ?? "fail");
      outcome = outcomeOf(shown.input, result, shown.at);
      if (outcome.status === "done") {
        closePdfFailure(result.value.output);
        toastDone(shown.input, result.value);
      } else showFailureOf(outcome, true);
    } finally {
      retrying = false;
      written += 1;
    }
  }

  /** Runs a command, showing its failure as a message. */
  async function attempt(run: () => Promise<unknown>) {
    try {
      await run();
    } catch (e) {
      showToast({ tone: "error", message: describe(e) });
    }
  }
</script>

{#if work.stage === "home"}
  <Home {active} />
{:else}
<div class="screen convert" class:picking={work.stage === "picker"}>
  {#if work.stage === "picker" && work.picking}
    {@const file = work.picking}
    <ProfilePicker
      mode="use"
      file={file.path}
      detected={file.detected}
      {preselected}
      current={work.changing ? session?.profile.id : null}
      mostUsed={pickerHooks.mostUsed()}
      onpick={(id, lang) =>
        useProfile({ id, lang, reason: preselected?.id === id ? preselected.reason : "picked" })}
      onclose={closePicker}
      onchangefile={pickFile}
    />
  {:else if work.stage === "work" && session && input && format}
    <div class="main">
      <div class="back">
        <Button size="small" disabled={busy} onclick={closeFile}>
          <Icon name="chevron-left" size={14} />
          {t("home.home")}
        </Button>
      </div>
      <section class="source" aria-label={t("work.source")}>
        <FileSection path={input} disabled={busy} onchoose={pickFile} />
        {#if family}
          <ProfileSection
            profile={family}
            lang={session.profile.lang}
            reason={session.profile.reason}
            notes={profileNotes}
            disabled={busy}
            onchange={changeProfile}
            onvariant={useVariant}
            onzoom={() => (zooming = true)}
            onstarter={() =>
              attempt(() => newMarkdownDocument(family.id, session.profile.lang, folderOf(input)))}
          />
        {:else}
          <div class="gone">
            <p>{t("work.profileGone", { id: session.profile.id })}</p>
            <Button onclick={changeProfile}>{t("work.changeShort")}</Button>
          </div>
        {/if}
      </section>

      {#if format === "md"}
        {#if form}
          <FieldsSection {input} fields={form.fields} {labels} bind:values {missing} bind:writeBack />
        {:else if loadError}
          <Banner tone="error">{loadError}</Banner>
        {/if}
      {:else}
        <section class="word-note">
          <h2 class="step-title"><span class="step">03</span>{t("form.heading")}</h2>
          <p>{t("work.wordFields")}</p>
        </section>
      {/if}
    </div>

    <div class="side">
      <OutputSection
        format={outputFormat(format)}
        {outputs}
        {folder}
        {planned}
        chosen={chosenFolder !== null}
        disabled={busy}
        ontoggle={toggle}
        onchange={pickFolder}
        onreset={() => (chosenFolder = null)}
      >
        <Button variant="primary" size="large" disabled={busy || missing.length > 0} onclick={() => convert()}>
          {t("convert.button")}
          <Icon name="arrow-right" size={18} />
        </Button>
        {#if missing.length > 0 && !busy}
          <div class="missing">
            <p>{t("form.missing", { fields: missing.map((key) => labels[key]).join(", ") })}</p>
            <Button size="small" onclick={() => convert(true)}>{t("work.convertAnyway")}</Button>
          </div>
        {/if}
        {#if busy && !asking}
          <p class="busy" role="status">
            <Spinner label={t("convert.busy")} />
            {t(exporting ? "convert.busyPdf" : "convert.busy")}
          </p>
        {/if}
      </OutputSection>

      <div class="feedback" bind:this={feedback} aria-live="polite">
        {#if outcome?.status === "failed"}
          <Banner tone="error">{outcome.message}</Banner>
        {:else if outcome}
          {@const shown = outcome}
          <ResultSection
            result={shown.result}
            input={shown.input}
            at={shown.at}
            {retrying}
            onopen={(path) => attempt(() => api.openPath(path))}
            onreveal={(path) => attempt(() => api.revealPath(path))}
            onretry={retryPdf}
            ondetail={() => showFailureOf(shown)}
          />
        {/if}
      </div>
    </div>
  {/if}
</div>
{/if}

{#if asking}
  <ExistingDialog
    existing={asking.existing}
    kept={asking.kept}
    onanswer={(answer) => {
      const resolve = asking?.resolve;
      asking = null;
      resolve?.(answer);
    }}
  />
{/if}

{#if zooming && family && session}
  <PreviewWindow profile={family} initialLang={session.profile.lang} onclose={() => (zooming = false)} />
{/if}

<style>
  .convert {
    display: grid;
    grid-template-columns: minmax(0, 1fr) var(--output-col);
    align-items: start;
  }

  /* The picker fills the tab, and its groups scroll. */
  .convert.picking {
    display: flex;
    align-items: stretch;
    height: 100%;
  }

  .convert.picking > :global(.picker) {
    flex: 1;
  }

  .main,
  .side {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
    min-width: 0;
  }

  /* Sticky, so that Convert stays in view while a long form scrolls (D07). The column takes
     the page margins inside it, so that it sticks to the top of the window with its cards
     where they were; taller than the window, it scrolls on its own. The side padding keeps
     the card edges out of its clipping. */
  .side {
    position: sticky;
    top: 0;
    max-height: calc(100vh - var(--top-bar));
    margin: calc(-1 * var(--page-py) * var(--short)) -2px;
    padding: calc(var(--page-py) * var(--short)) 2px;
    overflow-y: auto;
  }

  .back {
    display: flex;
  }

  .source,
  .word-note {
    padding: 15px 20px 18px;
    border-radius: var(--radius-card);
    background: var(--card);
    box-shadow: var(--shadow-card);
  }

  .source {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1.15fr);
    gap: 14px 22px;
  }

  .word-note p,
  .gone p {
    margin: 0;
    color: var(--muted);
    font-size: 13px;
  }

  .gone {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .convert :global(.step-title) {
    display: flex;
    align-items: baseline;
    gap: 9px;
    margin: 0 0 10px;
    color: var(--head);
    font-size: 14.5px;
    font-weight: 600;
  }

  .convert :global(.step) {
    color: var(--jade);
    font-family: var(--font-mono);
    font-size: 11.5px;
    font-weight: 600;
  }

  .feedback {
    display: flex;
    flex-direction: column;
    gap: var(--gap);
  }

  .feedback:empty {
    display: none;
  }

  .missing {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 10px;
    color: var(--warn);
    font-size: 12.5px;
  }

  .missing p {
    flex: 1 1 12rem;
    margin: 0;
  }

  .busy {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0;
    color: var(--muted);
    font-size: 13px;
  }

  @media (max-width: 1099.98px) {
    .source {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
