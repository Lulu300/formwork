import { beforeEach, describe, expect, it } from "vitest";

import {
  type PdfFailure,
  closePdfFailure,
  pdfFailures,
  retryShownPdf,
  showPdfFailure,
  updatePdfFailure,
} from "./pdf-failure.svelte";

const error = { key: "", message: "LibreOffice could not export the PDF", detail: "soffice: exit 1" };
const failure = (document: string, retry = async () => {}): PdfFailure => ({
  input: document.replace(/\.docx$/, ".md"),
  document,
  failure: error,
  retry,
});

describe("the window of a failed PDF", () => {
  beforeEach(() => {
    pdfFailures.current = null;
    pdfFailures.retrying = false;
  });

  it("shows the last failure, wherever it came from, until its own document closes it", () => {
    showPdfFailure(failure("/w/a.docx"));
    showPdfFailure(failure("/w/b.docx"));
    expect(pdfFailures.current?.document).toBe("/w/b.docx");
    // The PDF of another document was made meanwhile: the window stays.
    closePdfFailure("/w/a.docx");
    expect(pdfFailures.current?.document).toBe("/w/b.docx");
    closePdfFailure("/w/b.docx");
    expect(pdfFailures.current).toBeNull();
  });

  it("shows a new failure of a retry only while the window is open", () => {
    updatePdfFailure(failure("/w/a.docx"));
    expect(pdfFailures.current).toBeNull();
    showPdfFailure(failure("/w/a.docx"));
    const again = { ...failure("/w/a.docx"), failure: { ...error, detail: "soffice: exit 2" } };
    updatePdfFailure(again);
    expect(pdfFailures.current).toBe(again);
  });

  it("retries the PDF one at a time, showing that it runs", async () => {
    let finish = () => {};
    let runs = 0;
    showPdfFailure(
      failure("/w/a.docx", () => {
        runs += 1;
        return new Promise((resolve) => (finish = resolve));
      }),
    );
    const first = retryShownPdf();
    expect(pdfFailures.retrying).toBe(true);
    await retryShownPdf();
    finish();
    await first;
    expect(runs).toBe(1);
    expect(pdfFailures.retrying).toBe(false);
  });
});
