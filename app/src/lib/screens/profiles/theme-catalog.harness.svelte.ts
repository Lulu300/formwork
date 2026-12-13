// Test harness: a reactive owner that holds the system fonts as a mounted component does.
// `theme-catalog.test.ts` compiles it for the browser, since effects do not run in the
// server build that Vitest uses.

import { flushSync } from "svelte";

import { themes, useSystemFonts } from "./theme-catalog.svelte";

export { flushSync, themes };

/** Mounts an owner of the system fonts and runs its effects; returns its unmount. */
export function mount(): () => void {
  const destroy = $effect.root(() => useSystemFonts());
  flushSync();
  return () => {
    destroy();
    flushSync();
  };
}
