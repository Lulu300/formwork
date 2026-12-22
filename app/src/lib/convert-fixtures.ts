// Synthetic form fields and outputs shared by the work screen tests.

import type { FormField } from "./api/documents";

export function field(key: string, extra: Partial<FormField> = {}): FormField {
  return { key, required: false, value: null, format: null, default: null, options: [], multiple: false, join: "line", word: true, ...extra };
}
