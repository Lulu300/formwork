import { render } from "svelte/server";
import { describe, expect, it, vi } from "vitest";

import type { ProfileEditor } from "./profile-editor.svelte";
import type { ReplaceSummary } from "./replace";
import TemplateNote from "./TemplateNote.svelte";

vi.stubGlobal("document", { documentElement: { lang: "en" } });

/** The note after adding a language, for `replaced`. */
function note(replaced: ReplaceSummary): string {
  const editor = { replaced } as unknown as ProfileEditor;
  return render(TemplateNote, { props: { editor, toFields: null } }).body;
}

describe("note after adding a language", () => {
  it("tpl_28 lists the fields marked in the new copy, even when none was matched", () => {
    const body = note({ lang: "en", matched: [], disabled: [], bodyStart: [], marked: ["Title", "Date"] });
    expect(body).toContain("2 fields marked in the new copy of the template: Title, Date");
  });

  it("says nothing about marks when none was made", () => {
    const body = note({ lang: "en", matched: [], disabled: ["Client"], bodyStart: [], marked: [] });
    expect(body).not.toContain("marked");
  });
});
