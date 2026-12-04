import { render } from "svelte/server";
import { beforeEach, describe, expect, it, vi } from "vitest";

import FieldsTab from "$lib/screens/profiles/FieldsTab.svelte";
import PlacePicker from "$lib/screens/profiles/PlacePicker.svelte";
import type { ProfileEditor } from "$lib/screens/profiles/profile-editor.svelte";
import { pendingCheck } from "$lib/screens/profiles/replace";
import ReplaceCheck from "$lib/screens/profiles/ReplaceCheck.svelte";

// Each link "clicks" as it renders (ClickStub), and the place it opens is recorded. A server
// render runs when its body is read.
const opened = vi.hoisted(() => vi.fn());
vi.mock("$lib/screens/settings/help.svelte", () => ({ openSettingsAt: opened }));
vi.mock("$lib/screens/settings/LinkButton.svelte", async () => ({ default: (await import("./ClickStub.svelte")).default }));
vi.stubGlobal("document", { documentElement: { lang: "en" } });

/** The anchors of Settings › Profiles and fields the links of a render open, in order. */
function anchors(): unknown[] {
  return opened.mock.calls.map(([section, anchor]) => `${section}#${anchor}`);
}

beforeEach(() => opened.mockClear());

describe("links from the profile pages to the help", () => {
  it("the Fields tab opens what Formwork does by itself", () => {
    const editor = { lang: "fr", rows: {}, languages: [], saved: { variants: {} }, id: null, family: { name: "Acme" } };
    void render(FieldsTab, { props: { editor: editor as unknown as ProfileEditor, attempt: async () => {} } }).body;
    expect(anchors()).toEqual(["fields#auto"]);
  });

  it("the place picker opens marking in Word, then in LibreOffice", () => {
    const props = { places: [], target: "text:x.yz", self: "version", labels: {}, lang: "fr", onchange: () => {} };
    void render(PlacePicker, { props }).body;
    expect(anchors()).toEqual(["fields#mark-word", "fields#mark-libreoffice"]);
  });

  it("the replace panel opens what Formwork does by itself", () => {
    const checked = pendingCheck("fr", { problems: [], matched: [], preview: true, pending: true }, {}, false);
    const editor = { checked, rows: { fr: [] } } as unknown as ProfileEditor;
    void render(ReplaceCheck, { props: { editor, attempt: async () => {} } }).body;
    expect(anchors()).toEqual(["fields#auto"]);
  });
});
