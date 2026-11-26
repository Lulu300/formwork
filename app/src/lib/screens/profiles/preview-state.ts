// What the preview of a variant shows, for the editor's preview column and the preview
// window: its pages, up to date or stale, a render, a failure, or nothing yet.

import type * as api from "$lib/api";
import type { RenderState } from "$lib/profiles.svelte";

/**
 * The state of a variant's preview:
 * - `loading` until its images are read;
 * - `running` while a render runs;
 * - `stale` for pages rendered before a change in the profile, which offer an update;
 * - `ready` for pages that show the profile;
 * - `failed` when a render failed and no pages are left to show;
 * - `none` without pages.
 */
export type PreviewState = "loading" | "running" | "stale" | "ready" | "failed" | "none";

/** The state of a preview read as `preview` (`undefined` until read) with the render `render`. */
export function previewState(preview: api.Preview | null | undefined, render: RenderState | undefined): PreviewState {
  if (render?.status === "running") return "running";
  if (preview?.files.length) return preview.stale ? "stale" : "ready";
  if (render?.status === "failed") return "failed";
  return preview === undefined ? "loading" : "none";
}
