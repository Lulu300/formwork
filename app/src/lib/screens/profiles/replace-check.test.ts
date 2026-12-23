import { render } from "svelte/server";
import { describe, expect, it, vi } from "vitest";

import type { Variant } from "#lib/api/profile.ts";
import type { Warning } from "#lib/api/results.ts";
import type { CheckProblem } from "#lib/api/templates.ts";
import type { ProfileEditor } from "./profile-editor.svelte";
import { type PendingCheck, pendingCheck } from "./replace";
import ReplaceCheck from "./ReplaceCheck.svelte";

// The plural rules follow the language of the page.
vi.stubGlobal("document", { documentElement: { lang: "en" } });

/** The panel for `checked`, in an editor whose French variant has the field "version" labelled "Version". */
function panel(checked: PendingCheck, variant: Partial<Variant> = {}): string {
  const editor = {
    checked,
    rows: { fr: [{ key: "version", label: "Version" }] },
    family: { variants: { fr: variant } },
  } as unknown as ProfileEditor;
  return render(ReplaceCheck, { props: { editor, attempt: async () => {} } }).body;
}

const problems: CheckProblem[] = [
  { id: "TPL-21", message: "the new template has no table of contents", location: null, fix: { kind: "body_start" } },
  { id: "TPL-20", message: "field version writes nowhere", location: null, fix: { kind: "field", key: "version" } },
];

describe("replace check panel", () => {
  it("tpl_23 lists each problem with its fix, and both choices while the previous template is kept", () => {
    const matched = [{ key: "date", target: "cc:date", moved_from: "cc:datum" }];
    const check = { problems, matched, preview: false, pending: true };
    const body = panel(pendingCheck("fr", check, { date: "Date" }, true));
    expect(body).toContain("Check of the new FR template");
    expect(body).toContain("2 problems found:");
    expect(body).toContain("The preview cannot be made with this template.");
    expect(body).toContain("TPL-21");
    expect(body).toContain("Change where the body starts");
    expect(body).toContain('aria-label="Place the field Version again"');
    expect(body).toContain("Undo");
    expect(body).toContain("Keep the new template");
    expect(body).toContain("Go back to the previous template");
  });

  it("tpl_23 says a clean check without the choices once nothing is pending", () => {
    const check = { problems: [], matched: [], preview: true, pending: false };
    const body = panel(pendingCheck("fr", check, {}, false));
    expect(body).toContain("No problem found");
    expect(body).not.toContain("Keep the new template");
  });

  it("tpl_28 lists the fields marked in the new copy inside the same panel", () => {
    const check = { problems: [], matched: [], preview: true, pending: true };
    const body = panel(pendingCheck("fr", check, { version: "Version" }, true, ["version"]));
    expect(body).toContain("1 field marked in the new copy of the template: Version");
    expect(body.match(/<section/g)).toHaveLength(1);
  });

  it("tpl_36 counts the texts a copy left untranslated, with the button to their window", () => {
    const untranslated: Warning = { id: "TPL-36", message: "12 fixed texts of the EN template are the same as in FR", location: null };
    const check = { problems: [], matched: [], preview: true, pending: true };
    const body = panel(pendingCheck("fr", check, {}, true, [], untranslated));
    expect(body).toContain("1 problem found:");
    expect(body).toContain("TPL-36");
    expect(body).toContain("Template texts…");
  });

  it("tpl_39 offers to repair a broken SharePoint part", () => {
    const broken: CheckProblem = {
      id: "TPL-39",
      message: "the SharePoint properties part customXml/item1.xml lost its root",
      location: null,
      fix: { kind: "repair_properties" },
    };
    const check = { problems: [broken], matched: [], preview: true, pending: false };
    const body = panel(pendingCheck("fr", check, {}, false));
    expect(body).toContain("TPL-39");
    expect(body).toContain("Repair");
  });

  it("tpl_14 offers one proofing language for styles proofed in another language, then says it is on", () => {
    const other: CheckProblem = {
      id: "TPL-14",
      key: "TPL-14.other-languages",
      message: "styles of the template proof their text in another language than fr: Heading 2",
      location: null,
    };
    const check = { problems: [other], matched: [], preview: true, pending: true };
    const off = panel(pendingCheck("fr", check, {}, true));
    expect(off).toContain("Check every style in French");
    const on = panel(pendingCheck("fr", check, {}, true), { align_proofing: true });
    expect(on).not.toContain("Check every style in French");
    expect(on).toContain("On: saved with the profile");
  });

  it("tpl_23 titles a check asked for later without calling the template new, and offers no choice", () => {
    const check = { problems, matched: [], preview: true, pending: false };
    const body = panel(pendingCheck("fr", check, { version: "Version" }, false));
    expect(body).toContain("Check of the FR template");
    expect(body).not.toContain("new FR template");
    expect(body).not.toContain("Go back to the previous template");
  });
});
