// What a conversion does about existing outputs (D17) and what it gave (D18).

import type { Converted, ExistingOutput, OnExisting, PdfError } from "./api/convert";
import type { CommandError, Output } from "./api/results";
import { extensionOf, fileName, type Format } from "./convert";

/** What to do with an existing output once the user answered. */
export type ExistingChoice = "keep_both" | "replace";

/** The answer of the existing-file window: a choice for each of the document and the PDF that exist. */
export interface ExistingAnswer {
  document?: ExistingChoice;
  pdf?: ExistingChoice;
  /** "Don't ask again": the choice that becomes the Settings rule; absent to ask again next time. */
  remember?: ExistingChoice;
}

/** What the existing-file window holds when the user continues. */
export interface ExistingState {
  /** The choice of each step: the document, then the PDF. */
  choices: Record<"document" | "pdf", ExistingChoice>;
  /** "Do the same for the PDF": the PDF takes the document's choice. */
  samePdf: boolean;
  /** The step "Don't ask again" was ticked on; `null` when it is not ticked. */
  rememberedOn: "document" | "pdf" | null;
}

/**
 * The answer of the existing-file window for the outputs that exist: the choice of each,
 * and the choice of the step "Don't ask again" was ticked on, which becomes the rule.
 */
export function existingAnswer(
  existing: { document?: ExistingOutput; pdf?: ExistingOutput },
  state: ExistingState,
): ExistingAnswer {
  const document = existing.document ? state.choices.document : undefined;
  const pdf = existing.pdf ? (document && state.samePdf ? document : state.choices.pdf) : undefined;
  const remember = state.rememberedOn === "pdf" ? pdf : state.rememberedOn === "document" ? document : undefined;
  return { document, pdf, remember };
}

/** The existing outputs of a conversion as the window asks about them: the document, and the PDF. */
export function existingByKind(existing: ExistingOutput[]): { document?: ExistingOutput; pdf?: ExistingOutput } {
  const isPdf = (output: ExistingOutput) => output.path.toLowerCase().endsWith(".pdf");
  return { document: existing.find((output) => !isPdf(output)), pdf: existing.find(isPdf) };
}

/** Whether `path` names a web page, which a theme partial result writes beside its failed PDF. */
export const isWebPage = (path: string) => ["html", "htm"].includes(extensionOf(path));

/**
 * The names the existing outputs get when both are kept: among `names`, the outputs
 * `output_paths` gives with "keep both", the one with the same extension as each.
 */
export function keptNames(
  existing: { document?: ExistingOutput; pdf?: ExistingOutput },
  names: string[],
): { document?: string; pdf?: string } {
  const kept = (output?: ExistingOutput) => {
    const name = output && names.find((path) => extensionOf(path) === extensionOf(output.path));
    return name ? fileName(name) : undefined;
  };
  return { document: kept(existing.document), pdf: kept(existing.pdf) };
}

/** One conversion run: its formats and its rule for existing files. */
export interface ConversionStep {
  to: Format[];
  on_existing: OnExisting;
}

/**
 * The conversions that apply an answer to the formats `to`: one with the answer's choice,
 * or, when the document and the PDF got different choices, the document, then the PDF alone.
 */
export function conversionSteps(to: Format[], answer: ExistingAnswer): ConversionStep[] {
  const { document, pdf } = answer;
  if (!document || !pdf || document === pdf || !to.includes("pdf")) {
    return [{ to, on_existing: document ?? pdf ?? "fail" }];
  }
  return [
    { to: to.filter((format) => format !== "pdf"), on_existing: document },
    { to: ["pdf"], on_existing: pdf },
  ];
}

/** What a conversion gave: done, its document without its PDF (partial), or nothing (failed). */
export type Outcome =
  | { status: "done" | "partial"; input: string; result: Output<Converted>; at: Date }
  | { status: "failed"; message: string };

/** The outcome of a conversion that wrote its document: partial when its PDF failed. */
export function outcomeOf(input: string, result: Output<Converted>, at = new Date()): Outcome {
  return { status: result.value.pdf_error ? "partial" : "done", input, result, at };
}

/** A failed PDF command as the PDF failure of a partial result, its technical detail apart. */
export function pdfFailure(error: CommandError): PdfError {
  const message = error.summary ?? error.message;
  return { key: "", message, detail: error.detail ?? message };
}

/**
 * A document's result once its PDF was made apart, e.g. retried: with the PDF and the
 * warnings of both, or with the PDF failure.
 */
export function withPdf(document: Output<Converted>, pdf: Output<Converted> | PdfError): Output<Converted> {
  if ("detail" in pdf) {
    // The engine the document's PDF was asked of stays, so a retry keeps its source.
    return { value: { ...document.value, pdf: undefined, pdf_error: pdf }, warnings: document.warnings };
  }
  return {
    value: { ...document.value, pdf: pdf.value.pdf, pdf_engine: pdf.value.pdf_engine, pdf_error: undefined },
    warnings: [...document.warnings, ...pdf.warnings],
  };
}
