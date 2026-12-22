// The conversion history of the app (D20), shared by the home page, the pinned folders
// and the profile picker: the recent files with their status and the "most used"
// profiles. Converting again goes through the work screen (`reconvertFile`); a failed PDF
// is retried from here (`retryPdf`, `pdfRetries`).

import type { ConvertRequest, ExistingOutput } from "./api/convert";
import type { Conversion, ProfileUse } from "./api/home";
import * as convertApi from "./api/convert";
import * as homeApi from "./api/home";
import * as resultsApi from "./api/results";
import { type ExistingAnswer, pdfFailure } from "./conversion-result";
import { fileName, retryEngine } from "./convert";
import { t } from "./i18n/current.svelte";
import { closePdfFailure, showPdfFailure } from "./pdf-failure.svelte";
import { type PdfRetry, retryPdfWith } from "./screens/home/home";
import { readAgain } from "./screens/home/view.svelte";
import { showFailure } from "./screens/settings/save.svelte";
import { appSettings, changeSettings } from "./settings.svelte";
import { showToast } from "./ui/toasts.svelte";
import { pdfMadeBy, pickerHooks } from "./work.svelte";

/** The most recent files a list may show (Settings › Home). */
export const MOST_RECENTS = 20;

/**
 * The recent files, newest first, with their status, and how many conversions used each
 * profile, most used first. Read again with `reloadHistory`.
 */
export const history = new (class {
  // Each read replaces them whole: no deep proxy over the list.
  recents = $state.raw<Conversion[]>([]);
  uses = $state.raw<ProfileUse[]>([]);
})();

/** Reads the recent files, their status and the profile counts again. */
async function reloadHistory(): Promise<void> {
  const [recents, uses] = await Promise.all([homeApi.recentFiles(MOST_RECENTS), homeApi.mostUsedProfiles()]);
  history.recents = recents;
  history.uses = uses;
}

/** The "Les plus utilisés" group of the profile picker; empty before the first conversion. */
export const mostUsed = (uses: ProfileUse[]) => uses.map((use) => ({ id: use.profile, count: use.count }));

pickerHooks.mostUsed = () => mostUsed(history.uses);

/** Removes a file from the recent files ("Remove from list"). */
export async function forgetFile(input: string): Promise<void> {
  await homeApi.forgetFile(input);
  await reloadHistory();
}

/** Says where a missing file went ("Locate…"): its conversions follow it. */
export async function relocateFile(from: string, to: string): Promise<void> {
  await homeApi.relocateFile(from, to);
  await reloadHistory();
}

/** The existing-file window of "Retry the PDF" while it asks (D17); the shell shows it. */
export const retryQuestion = $state<{
  current: {
    existing: { pdf?: ExistingOutput };
    kept: { pdf?: string };
    resolve: (answer: ExistingAnswer | null) => void;
  } | null;
}>({ current: null });

/** "Retry the PDF" from the home page, one at a time: the DOCX whose PDF is being exported. */
export const pdfRetries = $state<{ running: string | null }>({ running: null });

/**
 * "Retry the PDF" of a conversion whose PDF failed (D18), from the home page, after a
 * restart too: the same `export_pdf` as the work screen, with the settings' engine, or for
 * a theme PDF `export_theme_pdf` from the Markdown input, and the existing-file rule; with "Ask", an existing PDF is asked about in the same window first.
 * The history records the PDF, or its new failure. A message says the PDF was made; a
 * failure opens the window of the work screen (`showPdfFailure`), with its technical detail
 * and "Retry the PDF". The home page reads its lists again.
 */
export async function retryPdf(retry: PdfRetry): Promise<void> {
  if (pdfRetries.running) return;
  pdfRetries.running = retry.docx;
  const { pdf_engine, on_existing } = appSettings.settings;
  // The Settings engine, else the one the conversion used or was asked of: never the theme.
  const wordEngine = retryEngine(pdf_engine, retry.engine);
  const request: ConvertRequest = retry.theme
    ? { ...retry.theme, to: ["pdf"], pdf_engine: "theme" }
    : { input: retry.docx, to: ["pdf"], pdf_engine: wordEngine, output_dir: retry.outputDir };
  try {
    const exported = await retryPdfWith(on_existing, {
      existing: () => convertApi.existingOutputs(request),
      keptName: async () => {
        const names = await convertApi.outputPaths({ ...request, on_existing: "keep_both" }).catch(() => []);
        return names.length > 0 ? fileName(names[names.length - 1]) : undefined;
      },
      ask: (existing, kept) =>
        new Promise((resolve) => {
          retryQuestion.current = { existing, kept, resolve };
        }),
      remember: (choice) => changeSettings({ on_existing: choice }),
      exportPdf: (onExisting) =>
        retry.theme
          ? convertApi.exportThemePdf({ ...request, on_existing: onExisting })
          : convertApi.exportPdf(retry.docx, wordEngine, onExisting, retry.outputDir),
    });
    if (!exported) return;
    closePdfFailure(retry.document);
    const { pdf, output, pdf_engine: engine } = exported.value;
    const file = pdf ?? output;
    showToast({
      message: engine && engine !== "auto" ? pdfMadeBy(engine) : fileName(file),
      detail: [engine && engine !== "auto" ? fileName(file) : null, retry.changed ? t("home.retryChanged") : null]
        .filter(Boolean)
        .join(" · ") || undefined,
      actions: [{ label: t("convert.open"), run: () => void convertApi.openPath(file).catch(showFailure) }],
    });
  } catch (failure) {
    showPdfFailure({
      input: retry.input,
      document: retry.document,
      failure: pdfFailure(resultsApi.commandError(failure)),
      retry: () => retryPdf(retry),
    });
  } finally {
    pdfRetries.running = null;
    readAgain();
  }
}

/** Empties the history; the files stay on disk. */
export async function clearHistory(): Promise<void> {
  await homeApi.clearHistory();
  history.recents = [];
  history.uses = [];
}
