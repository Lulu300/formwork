// Test harness: a reactive owner that holds the system fonts as a mounted component does.
// `theme-catalog.test.ts` compiles it for the browser, since effects do not run in the
// server build that Vitest uses.

import { flushSync } from "svelte";

import { staleSystemFonts, themes, useSystemFonts } from "./theme-catalog.svelte";

export { flushSync, staleSystemFonts, themes };

/** Mounts an owner of the system fonts and runs its effects; returns its unmount and what a font menu calls when it opens. */
export function mount(): { unmount: () => void; open: () => void } {
  let open = () => {};
  const destroy = $effect.root(() => {
    open = useSystemFonts();
  });
  flushSync();
  return {
    open,
    unmount: () => {
      destroy();
      flushSync();
    },
  };
}
