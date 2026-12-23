import { render } from "svelte/server";
import { afterEach, describe, expect, it, vi } from "vitest";

import { loadLanguage } from "#lib/i18n/current.svelte.ts";
import { nav } from "#lib/nav.svelte.ts";
import FieldsTab from "#lib/screens/profiles/FieldsTab.svelte";
import PlacePicker from "#lib/screens/profiles/PlacePicker.svelte";
import type { ProfileEditor } from "#lib/screens/profiles/profile-editor.svelte.ts";
import { pendingCheck } from "#lib/screens/profiles/replace.ts";
import ReplaceCheck from "#lib/screens/profiles/ReplaceCheck.svelte";
import FieldsSection from "./FieldsSection.svelte";
import { anchorId, helpRequest, openSettingsAt } from "./help.svelte";

// The UI language is set on the page; the plural rules follow it.
vi.stubGlobal("document", { documentElement: { lang: "en" } });

afterEach(async () => {
  await loadLanguage("en");
  helpRequest.place = null;
});

const section = () => render(FieldsSection).body;

describe("Settings › Profiles and fields", () => {
  it("has the anchors the profile pages link to", () => {
    const body = section();
    for (const anchor of ["auto", "mark-word", "mark-libreoffice"]) {
      expect(body).toContain(`id="${anchorId("fields", anchor)}"`);
    }
  });

  it("covers fields, the automatic marking, Word, LibreOffice, the body and keys", () => {
    const body = section();
    expect(body).toContain("What a field is");
    expect(body).toContain("What Formwork does by itself");
    expect(body).toContain("Your own file is never changed");
    expect(body).toContain("Mark a field in Word");
    expect(body).toContain("Mark a field in LibreOffice");
    expect(body).toContain("Where the body starts");
    expect(body).toContain("How keys are written");
  });

  it("gives the examples to copy", () => {
    const body = section();
    expect(body).toMatch(/<pre[^>]*>formwork:version<\/pre>/);
    expect(body).toMatch(/<pre[^>]*>\{\{formwork:version\}\}<\/pre>/);
    expect(body).toMatch(/<pre[^>]*>\{\{body\}\}<\/pre>/);
    expect(body).toContain('aria-label="Copy the tag"');
  });

  it("names the Word and LibreOffice menus in English", () => {
    const body = section();
    expect(body).toContain("File › Options › Customize Ribbon");
    expect(body).toContain("Developer › Properties");
    expect(body).toContain("In Tag, type formwork: and the key, such as formwork:version.");
    expect(body).toContain("set Show as to None");
    expect(body).toContain("Form › Content Controls › Plain Text");
    expect(body).toContain("Form › Content Controls › Properties, type the tag in Tag, such as formwork:version");
  });

  it("names the Word and LibreOffice menus in French", async () => {
    await loadLanguage("fr");
    const body = section();
    expect(body).toContain("Marquer un champ dans Word");
    expect(body).toContain("Fichier › Options › Personnaliser le ruban");
    expect(body).toContain("Développeur › Propriétés");
    expect(body).toContain("Dans Balise, tapez formwork: puis la clé, par exemple formwork:version.");
    expect(body).toContain("réglez Afficher en tant que sur Aucun");
    expect(body).toContain("Développeur › «\u00a0Contrôle du contenu de texte brut\u00a0»");
    expect(body).toContain("«\u00a0Case à cocher - Contrôle de contenu\u00a0»");
    expect(body).toContain("Formulaire › Contrôles de contenu › Propriétés, tapez la balise dans Étiquette");
  });

  it("links to no web page", async () => {
    for (const language of ["en", "fr"] as const) {
      await loadLanguage(language);
      const body = section();
      expect(body).not.toMatch(/https?:|href=|<a\b/);
    }
  });
});

describe("openSettingsAt", () => {
  it("shows the Settings tab and asks for the section and its anchor", () => {
    nav.showTab("profiles");
    openSettingsAt("fields", "mark-word");
    expect(nav.tab).toBe("settings");
    expect(helpRequest.place).toEqual({ section: "fields", anchor: "mark-word" });
  });

  it("closes the in-app window the link sits in", () => {
    const close = vi.fn();
    const link = { closest: (selector: string) => (selector === "dialog" ? { close } : null) };
    openSettingsAt("fields", "mark-libreoffice", link as unknown as Element);
    expect(close).toHaveBeenCalledOnce();
    expect(helpRequest.place).toEqual({ section: "fields", anchor: "mark-libreoffice" });
  });
});

describe("links from the profile pages", () => {
  it("the place picker links to marking in Word and in LibreOffice", () => {
    const props = { places: [], target: "text:x.yz", self: "version", labels: {}, lang: "fr", onchange: () => {} };
    const body = render(PlacePicker, { props }).body;
    expect(body).toContain("A place missing from the list? Mark it in your template:");
    expect(body).toContain("in Word");
    expect(body).toContain("in LibreOffice");
  });

  it("the replace panel links to what Formwork does by itself", () => {
    const checked = pendingCheck("fr", { problems: [], matched: [], preview: true, pending: true }, {}, false);
    const editor = { checked, rows: { fr: [] } } as unknown as ProfileEditor;
    const body = render(ReplaceCheck, { props: { editor, attempt: async () => {} } }).body;
    expect(body).toContain("How Formwork finds the fields in a new template");
  });

  it("the Fields tab links to what Formwork does by itself", () => {
    const editor = { lang: "fr", rows: {}, languages: [], saved: { variants: {} }, id: null, family: { name: "Acme" } };
    const props = { editor: editor as unknown as ProfileEditor, attempt: async () => {} };
    const body = render(FieldsTab, { props }).body;
    expect(body).toContain("How Formwork finds and marks the fields");
  });
});
