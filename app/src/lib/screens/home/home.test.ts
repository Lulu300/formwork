import { describe, expect, it, vi } from "vitest";

import type { Converted, ExistingOutput } from "$lib/api/convert";
import type { Conversion, FolderItem, PinnedFolder } from "$lib/api/home";
import type { ProfileFamily, Variant } from "$lib/api/profile";
import type { Output } from "$lib/api/results";
import {
  folderHolding,
  documentDate,
  folderFormats,
  folderParts,
  folderProfile,
  languageTag,
  formatName,
  openOptions,
  formatList,
  oneAtATime,
  type PdfRetrySteps,
  openTargets,
  pdfRetry,
  retryPdfWith,
  pinChoices,
  pinnedFrom,
  profileLabel,
  shortWhen,
  shownRecents,
  statusText,
  writtenFormats,
  statusTone,
  withPinned,
} from "./home";
import { FolderTree } from "./tree.svelte";
import type { ExistingAnswer } from "$lib/conversion-result";
import { type Format, folderOutputDir } from "$lib/convert";
import { mostUsed } from "$lib/history.svelte";

function conversion(input: string, change: Partial<Conversion> = {}): Conversion {
  return {
    input,
    time: 0,
    profile: "corp",
    lang: "fr",
    formats: ["docx"],
    output: input.replace(/\.md$/, ".docx"),
    pdf: null,
    review: null,
    status: "up_to_date",
    existing: [],
    ...change,
  };
}

describe("recent files", () => {
  const recents = ["a", "b", "c", "d", "e", "f"].map((name) => conversion(`/work/${name}.md`));

  it("lists as many files as the Settings count, newest first", () => {
    expect(shownRecents(recents, 5).map((recent) => recent.input)).toEqual([
      "/work/a.md",
      "/work/b.md",
      "/work/c.md",
      "/work/d.md",
      "/work/e.md",
    ]);
    expect(shownRecents(recents, 3)).toHaveLength(3);
    expect(shownRecents(recents, 20)).toHaveLength(6);
    expect(shownRecents(recents, 0)).toEqual([]);
  });
});

describe("most used profiles", () => {
  it("come from the history counts, most used first", () => {
    expect(mostUsed([{ profile: "corp", count: 3 }, { profile: "memo", count: 1 }])).toEqual([
      { id: "corp", count: 3 },
      { id: "memo", count: 1 },
    ]);
    expect(mostUsed([])).toEqual([]);
  });
});

describe("status", () => {
  it("names the formats up to date, in the UI language", () => {
    const both = conversion("/a.md", { formats: ["docx", "pdf"], pdf: "/a.pdf" });
    expect(statusText(both, "fr")).toEqual({ key: "home.upToDate", params: { formats: "Word et PDF" } });
    expect(statusText(both, "en").params).toEqual({ formats: "Word and PDF" });
    const back = conversion("/a.docx", { formats: ["md"], output: "/a.md" });
    expect(statusText(back, "fr").params).toEqual({ formats: "Markdown" });
    expect(formatList(["md", "pdf"], "en")).toBe("Markdown and PDF");
  });

  it("names only the files written, whatever was asked for", () => {
    // A PDF asked for that failed: the document alone is up to date.
    const failed = conversion("/a.md", { formats: ["docx", "pdf"], pdf: null });
    expect(statusText(failed, "fr").params).toEqual({ formats: "Word" });
    // A PDF made apart, after the document.
    expect(writtenFormats(conversion("/a.md", { formats: ["docx"], pdf: "/a.pdf" }))).toEqual(["docx", "pdf"]);
    // A PDF alone.
    expect(writtenFormats(conversion("/a.md", { output: "/a.pdf", pdf: "/a.pdf" }))).toEqual(["pdf"]);
  });

  it("names the web page and where a PDF comes from when a theme was in play (V4-D12)", () => {
    const theme = conversion("/a.md", {
      formats: ["pdf", "html"],
      output: "/a.html",
      pdf: "/a.pdf",
      html: "/a.html",
      pdf_engine: "theme",
    });
    expect(writtenFormats(theme)).toEqual(["pdf", "html"]);
    expect(statusText(theme, "fr").params).toEqual({ formats: "PDF (thème) et Page web" });
    const word = { ...theme, formats: ["docx", "pdf", "html"] as Format[], output: "/a.docx", pdf_engine: "libreoffice" as const };
    expect(statusText(word, "en").params).toEqual({ formats: "Word, PDF (Word), and Web page" });
    // Without a theme, a PDF is just PDF.
    expect(formatName("pdf", "fr", "word")).toBe("PDF");
    expect(formatName("html", "en")).toBe("Web page");
  });

  it("never shows a PDF that failed as up to date, and offers to retry it while its DOCX exists", () => {
    // As read from the history after a restart: the PDF was asked for and failed.
    const failed = conversion("/w/a.md", {
      formats: ["docx", "pdf"],
      pdf_error: "pdf.failed",
      existing: ["/w/a.docx"],
    });
    expect(statusText(failed, "fr")).toEqual({ key: "home.upToDatePdfFailed", params: { formats: "Word" } });
    expect(statusTone(failed)).toBe("changed");
    expect(pdfRetry(failed)).toEqual({ docx: "/w/a.docx", input: "/w/a.md", document: "/w/a.docx" });
    // The DOCX is gone: nothing to export the PDF from.
    expect(pdfRetry({ ...failed, existing: [] })).toBeNull();
    // A Word input is its own DOCX; its PDF goes where its outputs went.
    const word = conversion("/w/b.docx", { output: "/out/b.md", formats: ["md", "pdf"], pdf_error: "pdf.failed" });
    expect(pdfRetry(word)).toEqual({ docx: "/w/b.docx", outputDir: "/out", input: "/w/b.docx", document: "/out/b.md" });
    expect(pdfRetry({ ...word, status: "missing" })).toBeNull();
    // A theme PDF comes from the Markdown input again, beside the document.
    const theme = conversion("/w/t.md", {
      formats: ["docx", "pdf"],
      output: "/w/T-V1.docx",
      pdf_error: "pdf.failed",
      pdf_engine: "theme",
      profile: "acme-report",
      lang: "es",
    });
    expect(pdfRetry(theme)).toEqual({
      docx: "/w/t.md",
      input: "/w/t.md",
      document: "/w/T-V1.docx",
      theme: {
        input: "/w/t.md",
        output: "/w/T-V1.pdf",
        profile: "acme-report",
        lang: "es",
        values: {},
        allow_missing: false,
      },
      changed: false,
    });
    // The values of the conversion come back, and a changed Markdown is said.
    const typed = { ...theme, values: { title: "Typed" }, allow_missing: true, status: "modified" as const };
    expect(pdfRetry(typed)).toMatchObject({
      theme: { values: { title: "Typed" }, allow_missing: true },
      changed: true,
    });
    expect(pdfRetry({ ...theme, profile: "", theme: "paper" })?.theme).toEqual({
      input: "/w/t.md",
      output: "/w/T-V1.pdf",
      theme: "paper",
      values: {},
      allow_missing: false,
    });
    expect(pdfRetry({ ...theme, status: "missing" })).toBeNull();
    // No failure, nothing to retry.
    expect(pdfRetry(conversion("/w/c.md", { existing: ["/w/c.docx"] }))).toBeNull();
    expect(pdfRetry(null)).toBeNull();
  });

  describe("retrying the PDF over an existing one", () => {
    const stale: ExistingOutput = { path: "/w/a.pdf", modified: 1 };
    /** The steps of a retry, recording what they were asked. */
    function steps(existing: ExistingOutput[], answer: ExistingAnswer | null) {
      const done = { asked: [] as unknown[], remembered: [] as string[], exported: [] as string[] };
      const result = { value: { output: "/w/a.pdf", pdf: "/w/a.pdf" }, warnings: [] } as unknown as Output<Converted>;
      const retry: PdfRetrySteps = {
        existing: async () => existing,
        keptName: async () => "a_2.pdf",
        ask: async (shown, kept) => {
          done.asked.push({ shown, kept });
          return answer;
        },
        remember: async (choice) => void done.remembered.push(choice),
        exportPdf: async (onExisting) => {
          done.exported.push(onExisting);
          return result;
        },
      };
      return { retry, done };
    }

    it('asks with "Ask" before writing over a PDF, as the work screen does', async () => {
      const { retry, done } = steps([stale], { pdf: "keep_both" });
      expect(await retryPdfWith("fail", retry)).not.toBeNull();
      expect(done.asked).toEqual([{ shown: { pdf: stale }, kept: { pdf: "a_2.pdf" } }]);
      expect(done.exported).toEqual(["keep_both"]);
      expect(done.remembered).toEqual([]);
    });

    it('saves "Don\'t ask again" and replaces when asked to', async () => {
      const { retry, done } = steps([stale], { pdf: "replace", remember: "replace" });
      await retryPdfWith("fail", retry);
      expect(done.remembered).toEqual(["replace"]);
      expect(done.exported).toEqual(["replace"]);
    });

    it("writes nothing when the window is cancelled", async () => {
      const { retry, done } = steps([stale], null);
      expect(await retryPdfWith("fail", retry)).toBeNull();
      expect(done.exported).toEqual([]);
    });

    it("asks nothing when no PDF is in the way, or when the rule decides", async () => {
      const free = steps([], null);
      await retryPdfWith("fail", free.retry);
      expect(free.done).toMatchObject({ asked: [], exported: ["fail"] });
      const ruled = steps([stale], null);
      await retryPdfWith("keep_both", ruled.retry);
      expect(ruled.done).toMatchObject({ asked: [], exported: ["keep_both"] });
    });
  });

  it("says when a file changed, went away or was never converted", () => {
    expect(statusText(conversion("/a.md", { status: "modified" }), "fr")).toEqual({ key: "home.modified" });
    expect(statusText(conversion("/a.md", { status: "missing" }), "fr")).toEqual({ key: "home.missing" });
    expect(statusText(null, "fr")).toEqual({ key: "home.never" });
    expect(statusText(null, "fr", "/w/a.md")).toEqual({ key: "home.writtenFrom", params: { name: "a.md" } });
    expect(statusTone(conversion("/a.md"))).toBe("ok");
    expect(statusTone(conversion("/a.md", { status: "modified" }))).toBe("changed");
    expect(statusTone(null)).toBe("none");
  });
});

describe("dates", () => {
  const now = new Date(2026, 10, 16, 15, 30).getTime();

  it("are relative today, then a day and a month, with the year of another year", () => {
    // French puts no-break spaces in "il y a 2 h".
    expect(shortWhen(now - 2 * 3_600_000, now, "fr")).toBe("il y a 2\u00a0h");
    expect(shortWhen(now - 24 * 3_600_000, now, "fr")).toBe("hier");
    expect(shortWhen(new Date(2026, 10, 2, 9).getTime(), now, "fr")).toBe("2 nov.");
    expect(shortWhen(new Date(2025, 9, 27, 9).getTime(), now, "en")).toBe("Oct 27, 2025");
  });
});

describe("document dates", () => {
  it("are written in the UI language, other texts stay as written", () => {
    expect(documentDate("2026-11-12", "fr")).toBe("12/11/2026");
    expect(documentDate("2026-11-12", "en")).toBe("11/12/2026");
    expect(documentDate("novembre 2026", "fr")).toBe("novembre 2026");
    expect(documentDate("2026-02-30", "fr")).toBe("2026-02-30");
  });
});

describe("files to open", () => {
  it("are the file and what its last conversion wrote, Markdown, then Word, then PDF", () => {
    const converted = conversion("/w/a.md", {
      formats: ["docx", "pdf"],
      pdf: "/w/a.pdf",
      existing: ["/w/a.docx", "/w/a.pdf"],
    });
    expect(openTargets("/w/a.md", converted)).toEqual([
      { format: "md", path: "/w/a.md" },
      { format: "docx", path: "/w/a.docx" },
      { format: "pdf", path: "/w/a.pdf" },
    ]);
  });

  it("include the web page, last", () => {
    const converted = conversion("/w/a.md", {
      formats: ["docx", "html"],
      html: "/w/a.html",
      existing: ["/w/a.docx", "/w/a.html"],
    });
    expect(openTargets("/w/a.md", converted).map((target) => target.format)).toEqual(["md", "docx", "html"]);
  });

  it("leave out what no longer exists and the review file", () => {
    const back = conversion("/w/b.docx", {
      formats: ["md"],
      output: "/w/b.md",
      review: "/w/b.review.md",
      existing: ["/w/b.review.md"],
    });
    expect(openTargets("/w/b.docx", back)).toEqual([{ format: "docx", path: "/w/b.docx" }]);
    expect(openTargets("/w/c.md", null)).toEqual([{ format: "md", path: "/w/c.md" }]);
  });
});

describe("pinned folders", () => {
  const notes: PinnedFolder = { path: "/docs/notes", profile: { id: "memo", lang: null }, output: { kind: "beside" } };
  const deep: PinnedFolder = { path: "/docs/notes/2026", profile: null, output: { kind: "general" } };

  it("hold the files inside them, the innermost first", () => {
    expect(folderHolding([notes, deep], "/docs/notes/2026/q4/a.md")).toBe(deep);
    expect(folderHolding([notes, deep], "/docs/notes/a.md")).toBe(notes);
    expect(folderHolding([notes, deep], "/docs/notes-old/a.md")).toBeUndefined();
  });

  it("use the default profile once their profile is deleted", () => {
    expect(folderProfile(notes, ["default", "memo"])).toEqual({ id: "memo", lang: null });
    expect(folderProfile(notes, ["default"])).toBeNull();
    expect(folderProfile(deep, ["default", "memo"])).toBeNull();
  });

  it("keep a built-in theme, which the picker checks once the themes are read", () => {
    const themed: PinnedFolder = { ...notes, profile: { id: "report", lang: null, theme: true } };
    expect(folderProfile(themed, ["default"])).toEqual(themed.profile);
    expect(openOptions(themed, ["default"]).folderProfile).toEqual({ id: "report", theme: true });
  });

  it("open their files with their profile and output (D19, D20)", () => {
    const installed = ["default", "memo"];
    expect(openOptions(notes, installed)).toEqual({
      folderProfile: { id: "memo", lang: undefined },
      folderOutput: { kind: "beside" },
    });
    expect(openOptions(deep, installed)).toEqual({ folderProfile: undefined, folderOutput: { kind: "general" } });
    expect(openOptions({ ...notes, profile: { id: "memo", lang: "en" } }, installed).folderProfile).toEqual({
      id: "memo",
      lang: "en",
    });
    expect(openOptions(undefined, installed)).toEqual({});
  });

  it("send the outputs next to the original, to the general folder or to their own", () => {
    expect(folderOutputDir({ kind: "beside" }, "/out")).toBeNull();
    expect(folderOutputDir({ kind: "general" }, "/out")).toBe("/out");
    expect(folderOutputDir({ kind: "general" }, null)).toBeNull();
    expect(folderOutputDir({ kind: "folder", path: "/docs/pdf" }, "/out")).toBe("/docs/pdf");
    // A file from no pinned folder follows the settings.
    expect(folderOutputDir(undefined, "/out")).toBe("/out");
  });

  it("are added at the end, or replaced in place", () => {
    const edited = { ...notes, output: { kind: "general" as const } };
    expect(withPinned([notes], deep)).toEqual([notes, deep]);
    expect(withPinned([notes, deep], edited)).toEqual([edited, deep]);
  });
});

describe("pin dialog", () => {
  it("starts on the default profile next to the original file", () => {
    const choices = pinChoices();
    expect(choices).toEqual({
      profile: "default",
      profileId: null,
      theme: false,
      lang: null,
      output: "beside",
      outputPath: null,
    });
    expect(pinnedFrom("/docs/a", choices)).toEqual({ path: "/docs/a", profile: null, output: { kind: "beside" } });
  });

  it("gives back the choices of a pinned folder", () => {
    const folder: PinnedFolder = {
      path: "/docs/cr",
      profile: { id: "minutes", lang: "en" },
      output: { kind: "folder", path: "/docs/cr/pdf" },
    };
    expect(pinnedFrom(folder.path, pinChoices(folder))).toEqual(folder);
  });

  it("pins a built-in theme without a language (V4-D12)", () => {
    const choices = { ...pinChoices(), profile: "folder" as const, profileId: "report", theme: true, lang: "fr" };
    const folder = pinnedFrom("/docs/a", choices);
    expect(folder?.profile).toEqual({ id: "report", lang: null, theme: true });
    expect(pinChoices(folder ?? undefined)).toMatchObject({ profileId: "report", theme: true });
  });

  it("waits for a profile or a folder to be chosen", () => {
    const base = pinChoices();
    expect(pinnedFrom("/docs/a", { ...base, profile: "folder" })).toBeNull();
    expect(pinnedFrom("/docs/a", { ...base, output: "folder" })).toBeNull();
    expect(pinnedFrom("/docs/a", { ...base, output: "general" })?.output).toEqual({ kind: "general" });
  });
});

describe("folder tree", () => {
  const file = (path: string): FolderItem => ({
    name: path.split("/").pop() ?? path,
    path,
    folder: false,
    modified: 1,
    conversion: null,
    source: null,
  });
  const folder = (path: string): FolderItem => ({ ...file(path), folder: true });

  /** A folder tree over `disk`, counting how often each folder is read. */
  function treeOver(disk: Record<string, FolderItem[] | "unreachable">) {
    const reads: string[] = [];
    const tree = new FolderTree("/root", async (dir) => {
      reads.push(dir);
      const items = disk[dir];
      if (items === undefined) throw new Error("gone");
      return items === "unreachable" ? { access: "unreachable", items: [] } : { access: "available", items };
    });
    return { tree, reads };
  }

  it("reads a subfolder only when it is opened, and once", async () => {
    const disk = {
      "/root": [folder("/root/a"), file("/root/x.md")],
      "/root/a": [folder("/root/a/b"), file("/root/a/y.md")],
      "/root/a/b": [file("/root/a/b/z.md")],
    };
    const { tree, reads } = treeOver(disk);
    await tree.refresh();
    expect(reads).toEqual(["/root"]);
    expect(tree.rows.map((row) => row.item.path)).toEqual(["/root/a", "/root/x.md"]);

    await tree.open("/root/a");
    await tree.open("/root/a/b");
    expect(tree.rows.map((row) => [row.item.path, row.level])).toEqual([
      ["/root/a", 0],
      ["/root/a/b", 1],
      ["/root/a/b/z.md", 2],
      ["/root/a/y.md", 1],
      ["/root/x.md", 0],
    ]);
    tree.close("/root/a");
    await tree.open("/root/a");
    expect(reads).toEqual(["/root", "/root/a", "/root/a/b"]);
  });

  it("keeps the open folders open when read again, and closes those that went away", async () => {
    const disk: Record<string, FolderItem[] | "unreachable"> = {
      "/root": [folder("/root/a"), folder("/root/c")],
      "/root/a": [file("/root/a/y.md")],
      "/root/c": [file("/root/c/w.md")],
    };
    const { tree } = treeOver(disk);
    await tree.refresh();
    await tree.open("/root/a");
    await tree.open("/root/c");

    disk["/root/a"] = [file("/root/a/y.md"), file("/root/a/new.md")];
    disk["/root"] = [folder("/root/a")];
    delete disk["/root/c"];
    await tree.refresh();
    expect([...tree.expanded]).toEqual(["/root/a"]);
    expect(tree.rows.map((row) => row.item.path)).toEqual(["/root/a", "/root/a/y.md", "/root/a/new.md"]);
  });

  it("marks an opened subfolder as expanded, for its chevron, and a closed one as not", async () => {
    const { tree } = treeOver({ "/root": [folder("/root/a")], "/root/a": [file("/root/a/y.md")] });
    await tree.refresh();
    expect(tree.expanded.has("/root/a")).toBe(false);
    await tree.toggle("/root/a");
    expect(tree.expanded.has("/root/a")).toBe(true);
    await tree.refresh();
    expect(tree.expanded.has("/root/a")).toBe(true);
    await tree.toggle("/root/a");
    expect(tree.expanded.has("/root/a")).toBe(false);
  });

  it("reads one folder at a time when asked again meanwhile (focus and tab switch)", async () => {
    let release = () => {};
    const reads: string[] = [];
    const tree = new FolderTree("/root", (dir) => {
      reads.push(dir);
      return new Promise((resolve) => {
        release = () => resolve({ access: "available", items: [] });
      });
    });
    const first = tree.refresh();
    const second = tree.refresh();
    const third = tree.refresh();
    expect(reads).toEqual(["/root"]);
    release();
    await first;
    // One more reading after the running one, for what changed meanwhile; not one per call.
    await vi.waitFor(() => expect(reads).toEqual(["/root", "/root"]));
    release();
    await Promise.all([second, third]);
    expect(reads).toEqual(["/root", "/root"]);
  });

  it("hands the failure of the reading a call waits for to that call, the one after too", async () => {
    // The first reading succeeds, the one after it fails.
    const settles: Array<() => void> = [];
    let reads = 0;
    const read = oneAtATime(() => {
      reads += 1;
      const fails = reads > 1;
      return new Promise<void>((resolve, reject) => {
        settles.push(() => (fails ? reject(new Error("gone")) : resolve()));
      });
    });
    const first = read();
    const second = read();
    settles[0]();
    await first;
    await vi.waitFor(() => expect(reads).toBe(2));
    settles[1]();
    await expect(second).rejects.toThrow("gone");
  });

  it("shows a folder that cannot be read as unreachable, not empty", async () => {
    const { tree } = treeOver({ "/root": [folder("/root/nas")], "/root/nas": "unreachable" });
    await tree.refresh();
    await tree.open("/root/nas");
    expect(tree.listings.get("/root/nas")?.access).toBe("unreachable");
    await tree.open("/root/gone");
    expect(tree.listings.get("/root/gone")?.access).toBe("unreachable");
  });
});

describe("profileLabel", () => {
  it("shows the profile name first and keeps the full title for tooltips (D04)", () => {
    const family = { name: "Rapport", organization: "Acme Industries", kind: "Note" } as ProfileFamily;
    expect(profileLabel(family, "acme")).toEqual({ name: "Rapport", title: "Acme Industries — Rapport" });
    expect(profileLabel(undefined, "gone")).toEqual({ name: "gone", title: "gone" });
  });
});

describe("languages and formats of the home page", () => {
  it("tag a conversion's language, and leave out one that is not known", () => {
    expect(languageTag("fr")).toBe("FR");
    expect(languageTag("und")).toBeNull();
    expect(languageTag("")).toBeNull();
  });

  it("name in a pinned folder's header only the formats its profile or theme can make", () => {
    const word: Variant = { template: "templates/fr.docx", body: null, fields: {}, options: {} };
    const themeOnly: Variant = { body: null, fields: {}, options: {} };
    const notes: ProfileFamily = {
      id: "orbis-notes",
      name: "Notes",
      default_lang: "en",
      variants: { en: themeOnly },
      theme: {},
    };
    const report: ProfileFamily = {
      id: "acme-report",
      name: "Rapport",
      default_lang: "fr",
      variants: { fr: word, es: themeOnly },
      theme: { base: "report" },
    };
    expect(folderParts({ id: "paper", lang: null, theme: true }, undefined)).toBe("theme");
    expect(folderParts({ id: "orbis-notes", lang: null }, notes)).toBe("theme");
    expect(folderParts({ id: "acme-report", lang: "es" }, report)).toBe("theme");
    expect(folderParts({ id: "acme-report", lang: null }, report)).toBe("word+theme");
    // A pinned language the profile no longer has: its default one's, as the work screen says.
    expect(folderParts({ id: "acme-report", lang: "de" }, report)).toBe("word+theme");
    expect(folderParts({ id: "acme-report", lang: "de" }, { ...report, default_lang: "es" })).toBe("theme");
    expect(folderParts(null, undefined)).toBe("word");
    const settings: Format[] = ["docx", "pdf"];
    expect(folderFormats(settings, "theme")).toEqual(["pdf"]);
    expect(folderFormats(settings, "word+theme")).toEqual(["docx", "pdf"]);
    expect(folderFormats(["docx"], "theme")).toEqual(["pdf"]);
  });
});
