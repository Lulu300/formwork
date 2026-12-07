// What the Settings sections look up on this computer, kept while the app runs: a section
// is mounted only while it is shown, and shown again it shows what was found at once
// instead of looking again.

import * as api from "$lib/api";
import { type CommandLine, commandLine } from "./agents";

/** The look-ups made so far. */
export const lookups = $state<{
  /** The PDF engines found; `null` while looking, `"failed"` when the look-up failed. */
  engines: api.PdfEngines | "failed" | null;
  /** When the engines were last looked up; `null` until the first look-up ends. */
  enginesAt: Date | null;
  /** The CLI found; `null` while looking, `"failed"` when the look-up failed. */
  cli: CommandLine | "failed" | null;
}>({ engines: null, enginesAt: null, cli: null });

let enginesAsked = false;
let cliAsked = false;

/** Looks the PDF engines up, again when asked again ("Redetect"). */
export async function detectEngines(): Promise<void> {
  enginesAsked = true;
  lookups.engines = null;
  lookups.engines = await api.detectPdfEngines().catch(() => "failed" as const);
  lookups.enginesAt = new Date();
}

/** Looks the PDF engines up the first time a section shows them. */
export function detectEnginesOnce(): void {
  if (!enginesAsked) void detectEngines();
}

/** Looks the CLI up the first time a section shows it. */
export function lookUpCommandLineOnce(): void {
  if (cliAsked) return;
  cliAsked = true;
  commandLine().then(
    (found) => (lookups.cli = found),
    () => (lookups.cli = "failed"),
  );
}
