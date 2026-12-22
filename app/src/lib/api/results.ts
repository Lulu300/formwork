// What a command gives back: a value with its warnings, or an error.

/** A non-fatal problem, identified by its pitfall ID. */
export interface Warning {
  id: string;
  /** The catalog key of the message, e.g. `TPL-14.other-languages`. */
  key?: string;
  /** The explanation, in the UI language. */
  message: string;
  location: { line: number } | { paragraph: { part: string; index: number } } | null;
}

/** A value and the warnings raised while producing it. */
export interface Output<T> {
  value: T;
  warnings: Warning[];
}

/** What failed: the window asks before retrying an existing output or profile (`FailureKind`); a `cancelled` request was superseded by a newer one. */
type FailureKind = "output_exists" | "profile_exists" | "cancelled" | "other";

/** A failed command (`CommandError`). */
export interface CommandError {
  /** The engine message, in the UI language, with any technical detail last, under its label. */
  message: string;
  /** The message without its technical detail; only with a detail. */
  summary?: string;
  /** What a library, the OS or an engine reported, kept as it is; only with a detail. */
  detail?: string;
  kind: FailureKind;
  /** The existing output file (`output_exists`) or profile id (`profile_exists`). */
  subject: string | null;
}

/** A rejected command as a `CommandError`; any other error is of kind `other`. */
export function commandError(error: unknown): CommandError {
  if (typeof error === "object" && error !== null && "kind" in error && "message" in error) {
    return error as CommandError;
  }
  const message =
    typeof error === "object" && error !== null && "message" in error
      ? String((error as { message: unknown }).message)
      : String(error);
  return { message, kind: "other", subject: null };
}
