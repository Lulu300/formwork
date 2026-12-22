import { beforeEach, describe, expect, it, vi } from "vitest";

import type { Converted } from "./api/convert";
import type { CommandError, Output } from "./api/results";
import * as convertApi from "./api/convert";
import { pdfRetries, retryPdf } from "./history.svelte";
import { pdfFailures, retryShownPdf } from "./pdf-failure.svelte";

vi.mock("./api/convert", async (original) => ({
  ...(await original<typeof import("./api/convert")>()),
  existingOutputs: vi.fn(async () => []),
  exportPdf: vi.fn(),
}));

const retry = { docx: "/w/report.docx", input: "/w/report.md", document: "/w/report.docx" };
const failure: CommandError = {
  message: "LibreOffice could not export the PDF\n\nTechnical detail: exit 1",
  summary: "LibreOffice could not export the PDF",
  detail: "soffice: exit 1",
  kind: "other",
  subject: null,
};
const made = {
  value: { output: "/w/report.docx", pdf: "/w/report.pdf", pdf_engine: "libreoffice" },
  warnings: [],
} as unknown as Output<Converted>;

describe("retrying the PDF from the home page", () => {
  beforeEach(() => {
    pdfFailures.current = null;
    vi.mocked(convertApi.exportPdf).mockReset();
  });

  it("opens the failure window of the shell, with the technical detail", async () => {
    vi.mocked(convertApi.exportPdf).mockRejectedValue(failure);
    await retryPdf(retry);
    expect(pdfFailures.current).toMatchObject({
      input: "/w/report.md",
      document: "/w/report.docx",
      failure: { key: "", message: "LibreOffice could not export the PDF", detail: "soffice: exit 1" },
    });
    expect(pdfRetries.running).toBeNull();
  });

  it("retries from that window and closes it once the PDF is made", async () => {
    vi.mocked(convertApi.exportPdf).mockRejectedValueOnce(failure).mockResolvedValueOnce(made);
    await retryPdf(retry);
    await retryShownPdf();
    expect(convertApi.exportPdf).toHaveBeenCalledTimes(2);
    expect(pdfFailures.current).toBeNull();
  });

  it("runs one retry at a time", async () => {
    let finish = () => {};
    vi.mocked(convertApi.exportPdf).mockReturnValue(new Promise((resolve) => (finish = () => resolve(made))));
    const first = retryPdf(retry);
    expect(pdfRetries.running).toBe(retry.docx);
    await retryPdf(retry);
    await vi.waitFor(() => expect(convertApi.exportPdf).toHaveBeenCalledTimes(1));
    finish();
    await first;
    expect(convertApi.exportPdf).toHaveBeenCalledTimes(1);
    expect(pdfRetries.running).toBeNull();
  });
});
