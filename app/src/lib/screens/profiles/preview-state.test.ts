import { describe, expect, it } from "vitest";

import type * as api from "$lib/api";
import { previewState } from "./preview-state";

const pages = (stale?: boolean): api.Preview => ({
  lang: "fr",
  pages: 2,
  engine: "libreoffice",
  date: "2026-11-26T10:00:00",
  files: ["/cache/1.png", "/cache/2.png"],
  stale,
});

describe("preview state", () => {
  it("offers an update for pages rendered before a change in the profile", () => {
    expect(previewState(pages(true), undefined)).toBe("stale");
    expect(previewState(pages(false), undefined)).toBe("ready");
    // A render just made says nothing: it is up to date.
    expect(previewState(pages(), undefined)).toBe("ready");
  });

  it("shows a running render first, and the pages left after a failed one", () => {
    expect(previewState(pages(true), { status: "running" })).toBe("running");
    expect(previewState(pages(true), { status: "failed", message: "LibreOffice failed" })).toBe("stale");
    expect(previewState(null, { status: "failed", message: "LibreOffice failed" })).toBe("failed");
  });

  it("tells pages not read yet from no pages", () => {
    expect(previewState(undefined, undefined)).toBe("loading");
    expect(previewState(null, undefined)).toBe("none");
    expect(previewState({ ...pages(true), files: [] }, undefined)).toBe("none");
  });
});
