// The PDF of a converted document made as a step of its own: after the document when the user
// chose differently for the two existing files, or again after a failure.

import type { ConvertRequest, Converted, OnExisting, PdfEngine } from "./api/convert";
import type { Output } from "./api/results";
import * as convertApi from "./api/convert";
import * as resultsApi from "./api/results";
import { pdfFailure, withPdf } from "./conversion-result";
import { folderOf, inputFormat, retryEngine, withExtension } from "./convert";

/**
 * The PDF of a document just written, made apart: with its result, or with its failure.
 * A theme PDF comes from the Markdown input again, beside the document; any other from
 * the DOCX, with the engine of the settings now, e.g. LibreOffice chosen after Word failed.
 */
export async function exportPdfOf(
  document: Output<Converted>,
  asked: ConvertRequest,
  onExisting: OnExisting,
  settingsEngine: PdfEngine | null,
): Promise<Output<Converted>> {
  // A Markdown input gives the DOCX the PDF comes from; a Word input is that DOCX.
  const markdown = inputFormat(asked.input) === "md";
  const docx = markdown ? document.value.output : asked.input;
  const outputDir = markdown ? undefined : (asked.output_dir ?? folderOf(document.value.output));
  try {
    const pdf =
      // The source the conversion used or attempted, else the one it asked for.
      (document.value.pdf_engine ?? asked.pdf_engine) === "theme"
        ? await convertApi.exportThemePdf({ ...asked, output: withExtension(document.value.output, "pdf"), on_existing: onExisting })
        : await convertApi.exportPdf(
            docx,
            retryEngine(settingsEngine, document.value.pdf_engine, asked.pdf_engine),
            onExisting,
            outputDir,
          );
    return withPdf(document, pdf);
  } catch (e) {
    return withPdf(document, pdfFailure(resultsApi.commandError(e)));
  }
}
