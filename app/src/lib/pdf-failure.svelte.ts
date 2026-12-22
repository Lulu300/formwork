// The window of a PDF that could not be made (08-02, D18). The shell shows it above
// whatever tab is on screen (`PdfFailureHost`): a conversion of the work screen or a
// "Retry the PDF" of the home page may end while the user is on another tab.

import type { PdfError } from "./api/convert";

/** A PDF that could not be made, as its window shows it. */
export interface PdfFailure {
  /** The file converted. */
  input: string;
  /** The document written without its PDF; it names the failure. */
  document: string;
  failure: PdfError;
  /** Exports the PDF again, then shows how it went (`closePdfFailure`, `updatePdfFailure`). */
  retry: () => Promise<void>;
}

/** The failure whose window is shown, and whether its PDF is being exported again from it. */
export const pdfFailures = $state<{ current: PdfFailure | null; retrying: boolean }>({
  current: null,
  retrying: false,
});

/** Opens the window of a PDF failure, in place of the one shown. */
export function showPdfFailure(failure: PdfFailure): void {
  pdfFailures.current = failure;
}

/** Shows a new failure of the same document in its window, only if the window is open. */
export function updatePdfFailure(failure: PdfFailure): void {
  if (pdfFailures.current?.document === failure.document) pdfFailures.current = failure;
}

/** Closes the window if it shows the failure of `document`; of any document without one. */
export function closePdfFailure(document?: string): void {
  if (document === undefined || pdfFailures.current?.document === document) pdfFailures.current = null;
}

/** "Retry the PDF" of the window, one at a time. */
export async function retryShownPdf(): Promise<void> {
  const shown = pdfFailures.current;
  if (!shown || pdfFailures.retrying) return;
  pdfFailures.retrying = true;
  try {
    await shown.retry();
  } finally {
    pdfFailures.retrying = false;
  }
}
