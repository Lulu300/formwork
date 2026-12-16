<!-- The Convert tab's picker and work stages (SPEC §14, loaded on demand from
     ConvertScreen once a file is opened): the profile picker (D19), then the work screen
     (03-01 to 03-03, D22): 01 File and 02 Profile (or a built-in theme), 03 Document fields,
     04 Output with Convert and the result, and the way back to the home page. The formats
     and the PDF source follow what the chosen language of the profile allows: its Word
     template, its theme, or both (V4-D12). The document tools (WP-187b): the file's summary
     and Check under 01 File, and in the form the version history, "New version", the
     history editor and the front matter keys no field fills. -->
<script lang="ts">
  import LoadFailed from "$lib/ui/LoadFailed.svelte";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open } from "@tauri-apps/plugin-dialog";
  import { untrack } from "svelte";

  import * as api from "$lib/api";
  import FieldsSection from "$lib/components/FieldsSection.svelte";
  import FileSection from "$lib/components/FileSection.svelte";
  import ConversionOptions from "$lib/components/ConversionOptions.svelte";
  import OutputSection from "$lib/components/OutputSection.svelte";
  import ProfileSection from "$lib/components/ProfileSection.svelte";
  import ResultSection from "$lib/components/ResultSection.svelte";
  import {
    type ConversionChoices,
    ENGINE_NAMES,
    type ExistingAnswer,
    INPUT_EXTENSIONS,
    type Outcome,
    type Outputs,
    type PdfSource,
    allowedOnly,
    allowedOutputs,
    choiceFields,
    freshChoices,
    switchDefault,
    wrongExtension,
    conversionSteps,
    engineChoices,
    sourceOfChoice,
    defaultPdfSource,
    existingByKind,
    fileName,
    folderOf,
    folderOutputDir,
    copiesOf,
    formValues,
    keptNames,
    inputFormat,
    makesThemeOutput,
    missingFields,
    newestOnly,
    outcomeOf,
    outputFormat,
    outputFormats,
    outputTarget,
    pdfChoice,
    requestEngine,
    pdfSourceKey,
    retryEngine,
    themeKey,
    pdfFailure,
    profileStamp,
    loadedValues,
    rerunFolder,
    resultFiles,
    splitProperties,
    toggleWanted,
    usedFields,
    wantedOutputs,
    withExtension,
    withPdf,
  } from "$lib/convert";
  import {
    type DocumentKeys,
    documentKeys,
    keyValues,
    nextAuthor,
    readsKey,
    reloadedKeys,
  } from "$lib/document-tools";
  import { fieldLabel, t, uiLanguage } from "$lib/i18n/current.svelte";
  import { familyParts, hasTheme, hasWord, languageParts, themeBase } from "$lib/parts";
  import { builtInThemes, findTheme } from "$lib/parts.svelte";
  import { pdfEngines } from "$lib/probes";
  import { closePdfFailure, showPdfFailure, updatePdfFailure } from "$lib/pdf-failure.svelte";
  import { fileStem, patternKeys } from "$lib/profiles";
  import { findProfile, languageInText, profileList } from "$lib/profiles.svelte";
  import ProfilePicker from "$lib/screens/picker/ProfilePicker.svelte";
  import { preselect } from "$lib/screens/picker/picker";
  import { newMarkdownDocument } from "$lib/screens/profiles/actions";
  import { appSettings, changeSettings } from "$lib/settings.svelte";
  import Banner from "$lib/ui/Banner.svelte";
  import Button from "$lib/ui/Button.svelte";
  import { debounced } from "$lib/ui/debounce";
  import Icon from "$lib/ui/Icon.svelte";
  import { windowOpen } from "$lib/ui/Modal.svelte";
  import Spinner from "$lib/ui/Spinner.svelte";
  import { showToast } from "$lib/ui/toasts.svelte";
  import {
    changeProfile,
    closeFile,
    closePicker,
    openFile,
    pdfSourceTag,
    pickerHooks,
    revealLabel,
    useProfile,
    useVariant,
    work,
    type WorkProfile,
  } from "$lib/work.svelte";

  interface Props {
    /** The screen is the one shown. */
    active: boolean;
  }

  let { active }: Props = $props();

  /** How long the output paths wait after a change before they are read again, in milliseconds. */
  const OUTPUT_PATHS_DELAY = 200;

  const settings = $derived(appSettings.settings);
  /** The PDF source chosen with "from Word / Theme", for a variant with both parts. */
  let pdfSource = $state<PdfSource>("word");
  /** The profile variant and its outputs the PDF source was set for, so that new ones start from their default. */
  let sourceFor = "";
  const session = $derived(work.session);
  const input = $derived(session?.file.path ?? null);
  const format = $derived(input ? inputFormat(input) : null);
  /** The built-in theme the file converts with instead of a profile, if any. */
  const builtIn = $derived(session?.profile.theme ? findTheme(session.profile.id) : undefined);
  const family = $derived(session && !session.profile.theme ? findProfile(session.profile.id) : undefined);
  const variant = $derived(family?.variants[session?.profile.lang ?? ""]);
  /** Changes when the profile variant in use is saved, e.g. in the Profiles tab meanwhile. */
  const stamp = $derived(profileStamp(family, session?.profile.lang ?? ""));
  /** What the variant can produce: a built-in theme makes a PDF and a web page. */
  const parts = $derived(session?.profile.theme ? "theme" : family ? languageParts(family, session?.profile.lang) : "word");
  const allowed = $derived(allowedOutputs(format ?? "md", parts));
  /** The list of Word, PDF and Page web, for a Markdown file and a profile with both parts. */
  const rows = $derived(format === "md" && family !== undefined && familyParts(family) === "word+theme");
  /** The PDF source: the user's choice when the variant has both parts, else its only one. */
  const source = $derived<PdfSource>(format !== "md" || !hasTheme(parts) ? "word" : hasWord(parts) ? pdfSource : "theme");
  /** The name of the theme the PDF and the web page take, in the UI language. */
  const themeName = $derived.by(() => {
    const id = builtIn?.id ?? (family?.theme ? themeBase(family) : null);
    return id ? (findTheme(id)?.name ?? id) : null;
  });

  let form = $state.raw<api.Form | null>(null);
  let values = $state<Record<string, string>>({});
  /** The front matter keys no field fills, as the user sees them, and as the document holds them. */
  let keys = $state<DocumentKeys>();
  let loadedKeys: DocumentKeys | null = null;
  /** What the open file says about itself (`formwork info`). */
  let summary = $state.raw<api.DocumentSummary | null>(null);
  /** The document tool window open, if any. */
  let tool = $state<"version" | "history" | "check" | "info" | null>(null);
  let writeBack = $state(true);
  /** The boxes the user wants; the variant may not allow them all. */
  let wanted = $state<Outputs>({ document: true, pdf: false, html: false });
  /** What the options area sets for this file's conversion; reset with each new file. */
  let choices = $state<ConversionChoices>(freshChoices());
  /** The PDF engines found on this computer; `null` until the look-up answers or when it fails. */
  let foundEngines = $state<api.PdfEngine[] | null>(null);
  /** The folder chosen with "Modify…" for this file; `null` for the Settings one. */
  let chosenFolder = $state<string | null>(null);
  /** The files the conversion will write. */
  let planned = $state.raw<string[]>([]);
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
  let lastPdf: { onExisting: api.OnExisting; outputDir?: string; request: api.ConvertRequest } | null = null;
  /** Drops the forms of a profile or file that is no longer the chosen one. */
  const loads = newestOnly();
  let shownSession = 0;
  /** The last session whose "Convert again" ran. */
  let rerunDone = 0;

  /** The folder the outputs go to unless one is chosen here: the pinned folder's, else the Settings one. */
  const baseFolder = $derived(folderOutputDir(session?.file.folderOutput, settings.output_folder));
  const folder = $derived(chosenFolder ?? baseFolder ?? (input ? folderOf(input) : ""));
  const outputs = $derived(allowedOnly(wanted, allowed));
  /** The fields of the form the outputs use: those without a Word place only for a theme output. */
  const fields = $derived(form ? usedFields(form.fields, makesThemeOutput(outputs, source)) : []);
  const profileFields = $derived(family?.variants[session?.profile.lang ?? ""]?.fields);
  /** The fields that copy another one: read-only, never sent (WP-184). */
  const copies = $derived(copiesOf(fields, profileFields));
  const typed = $derived(fields.filter((field) => !(field.key in copies)));
  const missing = $derived(missingFields(typed, values));
  /**
   * No field of the form fills the authors: the Document group does (FMT-06). A field keyed
   * `author`, even one the form does not show, keeps the key: an empty value of a field means
   * its default, so the group could not clear it.
   */
  const withAuthor = $derived(!readsKey(fields, profileFields, "author") && !(profileFields && "author" in profileFields));
  /** The form's main fields and its document properties group (4.10). */
  const shown = $derived(splitProperties(fields, profileFields));
  const labels = $derived(
    Object.fromEntries(
      fields.map((field) => [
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
      namedTheme: file.namedTheme,
      markdown: inputFormat(file.path) === "md",
      folder: file.folderProfile,
      defaultProfile: settings.default_profile,
      available: profileList.profiles.map((profile) => profile.id),
      themes: builtInThemes().map((theme) => theme.id),
    });
  });
  /** The profile the file names when it is not installed: the conversion uses another one. */
  const profileNotes = $derived(
    session?.file.named && !findProfile(session.file.named)
      ? [t("work.namedMissing", { id: session.file.named })]
      : [],
  );
  const markdown = $derived(format === "md");
  /** The PDF can come from Word, from the theme, or both: the PDF row switches between them. */
  const switchable = $derived(format === "md" && parts === "word+theme");
  /** What applies to the PDF engine when the options leave it alone, as a name. */
  const engineDefault = $derived.by(() => {
    // As the conversion decides: the Settings engine, the document's, the profile's.
    const own = settings.pdf_engine ?? (markdown ? session?.file.pdfEngine : null) ?? variant?.options.pdf_engine;
    return own && own !== "auto" ? ENGINE_NAMES[own] : t("options.engineAuto");
  });
  /** The PDF can come from Word: the options area offers the Word engines. */
  const wordPdf = $derived(format !== "md" || hasWord(parts));
  /** The engine chosen in the options area, when it applies to where the PDF comes from. */
  const engineChosen = $derived(
    choices.engine && wordPdf && (!markdown || sourceOfChoice(choices.engine) === source) ? choices.engine : null,
  );
  /** The extensions that fit the chosen formats, when the output name has another one. */
  const wrongName = $derived(format ? wrongExtension(choices.output, format, outputs) : null);
  /** What the profile variant does without the options: its layout, typography, formulas and diagrams. */
  const profileDefaults = $derived({
    layoutOff: variant?.layout?.enabled === false,
    typographyOff: variant?.typography?.enabled === false,
    math: switchDefault(markdown ? session?.file.math : null, variant?.options.math !== false),
    mermaid: switchDefault(markdown ? session?.file.mermaid : null, variant?.options.mermaid !== false),
  });

  /** What Convert runs, without `allow_missing`. */
  const request = $derived<api.ConvertRequest | null>(
    session && input && format
      ? {
          input,
          to: outputFormats(format, outputs),
          pdf_engine: requestEngine(
            outputs,
            engineChosen ??
              (markdown
              ? pdfChoice(
                  source,
                  settings.pdf_engine,
                  themeKey(variant, session.file.pdfAsked),
                  variant,
                  session.file.pdfEngine,
                )
              : settings.pdf_engine),
          ),
          ...(session.profile.theme
            ? { theme: session.profile.id, lang: session.profile.lang || undefined }
            : { profile: session.profile.id, lang: session.profile.lang }),
          values:
            markdown && form
              ? {
                  ...formValues(typed, values),
                  ...(keys && loadedKeys ? keyValues(loadedKeys, keys, withAuthor) : {}),
                }
              : undefined,
          write_back: markdown && form !== null && writeBack,
          on_existing: settings.on_existing,
          ...outputTarget(chosenFolder, baseFolder),
          ...choiceFields(choices, format, folder),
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
        keys = undefined;
        loadedKeys = null;
        summary = null;
        tool = null;
        writeBack = true;
        choices = freshChoices();
        wanted = wantedOutputs(current.rerun?.formats ?? settings.default_formats);
        sourceFor = "";
        // "Convert again" keeps the folder of its last output, chosen only when it is not
        // where the outputs go anyway.
        chosenFolder = current.rerun
          ? rerunFolder(current.rerun.output, baseFolder ?? folderOf(current.file.path))
          : null;
        if (outcome?.status === "partial") closePdfFailure(outcome.result.value.output);
        outcome = null;
      }
      // A new profile or language, or new outputs for it (a Word template added meanwhile),
      // starts from its PDF source; "Convert again" keeps its own. Until the profile list
      // is read, the variant is unknown: its source comes once it is.
      const key = pdfSourceKey(current.profile, parts, Boolean(current.profile.theme || family));
      if (key !== sourceFor) {
        sourceFor = key;
        const rerunSource = current.id !== rerunDone ? current.rerun?.pdfSource : undefined;
        pdfSource = rerunSource ?? defaultPdfSource(parts, variant, current.file.pdfAsked);
      }
      void loadSummary(current.file.path);
      void loadForm(current.file.path, current.profile).then((loaded) => {
        // "Convert again" from the home page converts at once, unless a field is missing.
        if (loaded && current.rerun && current.id === shownSession && current.id !== rerunDone) {
          rerunDone = current.id;
          if (missing.length === 0 && !loadError) void convert();
        }
      });
    });
  });

  /**
   * The request as the output paths read it, as text: a change that leaves it the same,
   * e.g. the "write back" switch, asks nothing again.
   */
  const pathsKey = $derived.by(() => {
    if (!request) return "";
    // Only the values the profile's output name is made of change the files: no name pattern,
    // or a keystroke in another field, asks nothing again.
    const named = new Set(patternKeys(family?.output_name ?? ""));
    const values = Object.fromEntries(Object.entries(request.values ?? {}).filter(([key]) => named.has(key)));
    return JSON.stringify({ ...request, values: named.size > 0 ? values : undefined, write_back: undefined });
  });

  // The exact files the conversion will write, from the same rules as the conversion, read
  // again after each conversion and when the profile is saved, a moment after the last
  // keystroke; unknown while the input cannot be read. A stale answer is ignored.
  $effect(() => {
    const key = pathsKey;
    void stamp;
    void written;
    if (!key) {
      planned = [];
      return;
    }
    let stale = false;
    const read = debounced(() => {
      api.outputPaths(JSON.parse(key) as api.ConvertRequest).then(
        (paths) => {
          if (!stale) planned = paths;
        },
        () => {
          if (!stale) planned = [];
        },
      );
    }, OUTPUT_PATHS_DELAY);
    read();
    return () => {
      stale = true;
      read.cancel();
    };
  });

  // Only while the Convert tab is shown, as the home page does: the other tabs take their own drops.
  $effect(() => {
    if (!active) return;
    const unlisten = getCurrentWebview().onDragDropEvent(({ payload }) => {
      // The file cannot change while a conversion runs or a window is open.
      if (payload.type !== "drop" || busy || windowOpen()) {
        return;
      }
      if (payload.paths.length === 1) void openFile(payload.paths[0]);
      else showToast({ tone: "error", message: t("file.oneAtATime") });
    });
    return () => void unlisten.then((stop) => stop());
  });

  // The Markdown file is watched while it is open: when it changes on disk, the form is
  // read again and the values typed stay. The Word input and the built-in theme read the
  // front matter only at conversion, so nothing is watched for them.
  const watched = $derived(session && format === "md" && !session.profile.theme ? session.file.path : null);
  $effect(() => {
    const path = watched;
    if (!path) return;
    const failed = () => undefined;
    void api.watchOpenFile(path).catch(failed);
    const unlisten = api.onFileChanged((change) => {
      const current = work.session;
      if (change.path !== path || !current) return;
      if (change.exists) void reload(path, current.profile);
      else loadError = t("work.fileGone", { name: fileName(path) });
    });
    return () => {
      void api.watchOpenFile(null).catch(failed);
      void unlisten.then((stop) => stop());
    };
  });

  // The engines found, as Settings probes them, for the engine of the options area.
  $effect(() => {
    let stale = false;
    pdfEngines().then(
      (looked) => !stale && (foundEngines = looked.engines.found.map((engine) => engine.engine)),
      () => undefined,
    );
    return () => (stale = true);
  });

  /** The engine of the options area: the PDF source follows it, as the PDF row of the output says. */
  function chooseEngine(engine: api.PdfChoice | null) {
    choices.engine = engine;
    const chosen = sourceOfChoice(engine);
    if (chosen && switchable) pdfSource = chosen;
  }

  /** The PDF source of the output row: an engine chosen for the other source no longer applies. */
  function chooseSource(next: PdfSource) {
    pdfSource = next;
    if (choices.engine && sourceOfChoice(choices.engine) !== next) choices.engine = null;
  }

  /** The text shown for a failed command. */
  function describe(failure: unknown): string {
    return t("error.prefix", { message: api.commandError(failure).message });
  }

  /**
   * Loads the form of a Markdown input; none for a Word input or a built-in theme, which
   * reads the front matter only. `false` when a newer load replaced this one. With
   * `changed`, the file changed on disk: the fields the user did not type take its new values.
   */
  async function loadForm(path: string, profile: WorkProfile, changed = false): Promise<boolean> {
    loadError = null;
    const fresh = loads.start();
    if (inputFormat(path) !== "md" || profile.theme) {
      form = null;
      return true;
    }
    try {
      const loaded = await api.form(path, profile.id, profile.lang);
      if (!fresh()) return false;
      // The fields shown before the file changed, taken before `form` is replaced.
      const shown = form?.fields ?? [];
      const previous = changed ? shown : null;
      form = loaded;
      values = loadedValues(previous, loaded.fields, values, shown);
      // The keys belong to the document, not the profile: the ones typed stay.
      const read = documentKeys(loaded);
      keys = keys && loadedKeys ? reloadedKeys(loadedKeys, read, keys) : read;
      loadedKeys = read;
    } catch (e) {
      if (!fresh()) return false;
      loadError = describe(e);
    }
    return true;
  }

  /** Reads what the file says about itself; a failure leaves the summary out. */
  async function loadSummary(path: string) {
    const read = await api.documentSummary(path).catch(() => null);
    if (work.session?.file.path === path) summary = read;
  }

  /** Reads the form and the summary again after the file changed, keeping what the user typed. */
  function reload(path: string, profile: WorkProfile) {
    void loadSummary(path);
    return loadForm(path, profile, true);
  }

  /** The form read again from the file, e.g. for the history editor after a refused save. */
  async function freshForm(): Promise<api.Form | null> {
    if (session && input) await reload(input, session.profile);
    return form;
  }

  /** After a new version or a saved history: the form and summary again, and a message with any warning. */
  function toolDone(message: string, warnings: api.Warning[]) {
    if (session && input) void reload(input, session.profile);
    showToast({
      message,
      detail: warnings.map((warning) => `${warning.id}: ${warning.message}`).join("\n") || undefined,
    });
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
    wanted = toggleWanted(wanted, allowed, box, checked);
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
    lastPdf = { onExisting: policy, outputDir: asked.output_dir, request: asked };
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
    return exportPdfOf(document, asked, pdfStep.on_existing);
  }

  /**
   * The PDF of a document just written, made apart: with its result, or with its failure.
   * A theme PDF comes from the Markdown input again, beside the document; any other from
   * the DOCX, with the engine of the settings now, e.g. LibreOffice chosen after Word failed.
   */
  async function exportPdfOf(
    document: api.Output<api.Converted>,
    asked: api.ConvertRequest,
    onExisting: api.OnExisting,
  ): Promise<api.Output<api.Converted>> {
    const from = asked.input;
    // A Markdown input gives the DOCX the PDF comes from; a Word input is that DOCX.
    const markdown = inputFormat(from) === "md";
    const docx = markdown ? document.value.output : from;
    const outputDir = markdown ? undefined : (lastPdf?.outputDir ?? folderOf(document.value.output));
    try {
      const pdf =
        // The source the conversion used or attempted, else the one it asked for.
        (document.value.pdf_engine ?? asked.pdf_engine) === "theme"
          ? await api.exportThemePdf({ ...asked, output: withExtension(document.value.output, "pdf"), on_existing: onExisting })
          : await api.exportPdf(
              docx,
              retryEngine(settings.pdf_engine, document.value.pdf_engine, asked.pdf_engine),
              onExisting,
              outputDir,
            );
      return withPdf(document, pdf);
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
    const kept = keptNames(existing, names);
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
      .filter((file) => file.kind === "document" || file.kind === "pdf" || file.kind === "html")
      .map((file) => {
        if (file.kind === "pdf") return file.engine ? `PDF (${pdfSourceTag(file.engine)})` : "PDF";
        if (file.kind === "html") return t("work.webPage");
        return t(format === "md" ? "work.word" : "work.markdown");
      });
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
      if (!lastPdf) return;
      const result = await exportPdfOf(shown.result, lastPdf.request, lastPdf.onExisting);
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

<div class="screen convert" class:picking={work.stage === "picker"}>
  {#if work.stage === "picker" && work.picking}
    {@const file = work.picking}
    <ProfilePicker
      mode="use"
      file={file.path}
      detected={file.detected}
      {preselected}
      current={work.changing && !session?.profile.theme ? session?.profile.id : null}
      mostUsed={pickerHooks.mostUsed()}
      currentTheme={work.changing && session?.profile.theme ? session.profile.id : null}
      onpick={(id, lang) =>
        useProfile({ id, lang, reason: preselected?.id === id && !preselected.theme ? preselected.reason : "picked" })}
      onpicktheme={inputFormat(file.path) === "md"
        ? (id) =>
            useProfile({
              id,
              lang: file.detected?.lang ?? "",
              theme: true,
              reason: preselected?.theme && preselected.id === id ? preselected.reason : "picked",
            })
        : undefined}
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
        <FileSection
          path={input}
          disabled={busy}
          {summary}
          onchoose={pickFile}
          oninfo={() => (tool = "info")}
          oncheck={format === "md" ? () => (tool = "check") : undefined}
        />
        {#if family || builtIn}
          <ProfileSection
            profile={family}
            theme={builtIn}
            lang={session.profile.lang}
            reason={session.profile.reason}
            notes={profileNotes}
            disabled={busy}
            onchange={changeProfile}
            onvariant={useVariant}
            onzoom={() => (zooming = true)}
            onstarter={() =>
              family && attempt(() => newMarkdownDocument(family.id, session.profile.lang, folderOf(input)))}
          />
        {:else}
          <div class="gone">
            <p>{t("work.profileGone", { id: session.profile.id })}</p>
            <Button onclick={changeProfile}>{t("work.changeShort")}</Button>
          </div>
        {/if}
      </section>

      {#if format === "md" && builtIn}
        <section class="word-note">
          <h2 class="step-title"><span class="step">03</span>{t("form.heading")}</h2>
          <p>{t("work.themeFields")}</p>
        </section>
      {:else if format === "md"}
        {#if loadError}
          <Banner tone="error">{loadError}</Banner>
        {/if}
        {#if form}
          <FieldsSection
            {input}
            fields={shown.main}
            properties={shown.properties}
            {copies}
            {labels}
            bind:values
            {missing}
            bind:writeBack
            lang={session.profile.lang}
            bind:keys
            {withAuthor}
            tocSet={form.toc !== null}
            documentLang={form.lang}
            history={form.history}
            toolsDisabled={busy}
            onnewversion={() => (tool = "version")}
            onhistory={() => (tool = "history")}
          />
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
        {allowed}
        {rows}
        pdfSource={source}
        {switchable}
        {themeName}
        language={languageInText(session.profile.lang)}
        pdfTag={format === "md" && hasTheme(parts) && outputs.pdf ? pdfSourceTag(source) : null}
        {folder}
        {planned}
        chosen={chosenFolder !== null}
        disabled={busy}
        ontoggle={toggle}
        onsource={chooseSource}
        onchange={pickFolder}
        onreset={() => (chosenFolder = null)}
      >
        {#snippet options()}
          <ConversionOptions
            bind:choices
            {markdown}
            pdf={outputs.pdf && wordPdf}
            engines={engineChoices(foundEngines, switchable)}
            {engineDefault}
            {wrongName}
            profile={profileDefaults}
            disabled={busy}
            onengine={chooseEngine}
          />
        {/snippet}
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

{#if asking}
  {#await import("$lib/components/ExistingDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: ExistingDialog }}
    <ExistingDialog
      existing={asking.existing}
      kept={asking.kept}
      onanswer={(answer) => {
        const resolve = asking?.resolve;
        asking = null;
        resolve?.(answer);
      }}
    />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if tool === "version" && input && form}
  {#await import("$lib/components/NewVersionDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: NewVersionDialog }}
    <NewVersionDialog
      {input}
      author={nextAuthor(form.history, form.author)}
      ondone={(bumped) => toolDone(t("version.done", { version: bumped.value }), bumped.warnings)}
      onclose={() => (tool = null)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{:else if tool === "history" && input && form && session}
  {#await import("$lib/components/HistoryDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: HistoryDialog }}
    <HistoryDialog
      {input}
      history={form.history}
      hash={form.hash}
      table={variant?.version_table}
      author={nextAuthor(form.history, form.author)}
      lang={session.profile.lang || uiLanguage()}
      ondone={(saved) => toolDone(t("history.saved"), saved.warnings)}
      onrefresh={freshForm}
      onclose={() => (tool = null)}
    />
  {:catch}
    <LoadFailed />
  {/await}
{:else if tool === "check" && input}
  {#await import("$lib/components/CheckDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: CheckDialog }}
    <CheckDialog {input} onclose={() => (tool = null)} />
  {:catch}
    <LoadFailed />
  {/await}
{:else if tool === "info" && input && summary}
  {#await import("$lib/components/InfoDialog.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: InfoDialog }}
    <InfoDialog {input} {summary} onclose={() => (tool = null)} />
  {:catch}
    <LoadFailed />
  {/await}
{/if}

{#if zooming && family && session}
  {#await import("$lib/screens/profiles/PreviewWindow.svelte")}
    <Spinner label={t("editor.loading")} />
  {:then { default: PreviewWindow }}
    <PreviewWindow profile={family} initialLang={session.profile.lang} onclose={() => (zooming = false)} />
  {:catch}
    <LoadFailed />
  {/await}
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
