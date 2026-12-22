import { describe, expect, it } from "vitest";

import type { ProfileFamily, ProfileField } from "../api/profile";
import type { LinkBlock, PropertyLink } from "../api/templates";
import { changes } from "./changes";
import { toField, toRows } from "./rows";
import { keptLinks, linkSwitch, listedProperties, propertyRow } from "./targets";

describe("linking a property field (TPL-40)", () => {
  const rows = (fields: Record<string, ProfileField>) => toRows(fields);
  const FIELDS: Record<string, ProfileField> = {
    title: { target: "cc:formwork:title" },
    "title-2": { source: "title", target: "prop:Title" },
    company: { target: "prop:Company" },
    mood: { target: "prop:Mood" },
    keywords: { target: "prop:Keywords", disabled: true },
  };
  const all = rows(FIELDS);

  const state = (property: string, blocked: LinkBlock | null = null): PropertyLink => ({
    property,
    linked: false,
    blocked,
  });
  const reasonOf = (name: string, blocked: LinkBlock, rows = all) =>
    linkSwitch(name, state(name, blocked), ["Title"], rows).reason;

  it("lists the properties every conversion writes, those a field writes and those linked", () => {
    expect(listedProperties(all, [])).toEqual(["Title", "Subject", "Author", "Keywords", "Company"]);
    // A profile made before 4.10 has no property field: the author is listed all the same.
    expect(listedProperties(rows({ owner: { target: "cc:formwork:owner" } }), ["creator", "Mood"])).toEqual([
      "Title",
      "Subject",
      "Author",
      "Mood",
    ]);
  });

  it("shows a property on only when it is linked and the engine can make the link", () => {
    expect(linkSwitch("Title", state("Title"), ["title"], all)).toEqual({ checked: true, disabled: false, reason: null });
    expect(linkSwitch("Title", state("Title"), [], all)).toEqual({ checked: false, disabled: false, reason: null });
    // Saved as linked, but the link cannot be made: off and disabled, never on.
    const blocked = linkSwitch("Company", state("Company", { reason: "no_control", key: "company" }), ["Company"], all);
    expect(blocked).toMatchObject({ checked: false, disabled: true });
    // A control the rows alone cannot judge (a date picker): the engine's answer decides.
    const control = linkSwitch("Title", state("Title", { reason: "control", control: "Date" }), ["Title"], all);
    expect(control).toMatchObject({ checked: false, disabled: true });
    // Until the engine answers, the switch stays off.
    expect(linkSwitch("Title", undefined, ["Title"], all)).toEqual({ checked: false, disabled: true, reason: null });
  });

  it("says in plain words why each TPL-40 case cannot be linked, and what to do", () => {
    expect(reasonOf("Mood", { reason: "custom" })).toEqual({ key: "fields.linkCustom", params: { name: "Mood" }, add: false });
    expect(reasonOf("Author", { reason: "no_field" })).toEqual({
      key: "fields.linkNoField",
      params: { name: "Author" },
      add: true,
    });
    expect(reasonOf("Keywords", { reason: "no_field" })).toEqual({
      key: "fields.linkDisabled",
      params: { name: "Keywords" },
      add: false,
    });
    expect(reasonOf("Company", { reason: "no_control", key: "company" })).toEqual({
      key: "fields.linkNoControl",
      params: { name: "Company", key: "company" },
      add: false,
    });
    expect(reasonOf("Title", { reason: "control", control: "Date" })).toEqual({
      key: "fields.linkControl",
      params: { name: "Title", control: "Date" },
      add: false,
    });
  });

  it("adds the field of a property as a new profile gets it", () => {
    const fields = (key: string, taken: string[]) => {
      const row = propertyRow(key, taken, (usual) => `Label of ${usual}`);
      return [row.key, toField(row)];
    };
    // Under another key the field shows the property's name, and reads its key.
    expect(fields("Title", ["title"])).toEqual([
      "title-2",
      { source: "title", label: "Label of title", target: "prop:Title" },
    ]);
    expect(fields("Subject", [])).toEqual([
      "subject",
      { source: "subtitle", label: "Label of subject", target: "prop:Subject" },
    ]);
    expect(fields("Author", [])).toEqual(["author", { target: "prop:Author" }]);
  });

  it("keeps only the links of enabled standard property fields", () => {
    expect(keptLinks(["title", "Company", "Keywords", "Mood"], all)).toEqual([
      "title",
      "Company",
    ]);
    expect(keptLinks(["creator"], rows({ author: { target: "prop:Author" } }))).toEqual(["creator"]);
  });

  it("lists a changed link as an unsaved change", () => {
    const saved = {
      variants: { fr: { fields: {}, options: {} } },
    } as unknown as ProfileFamily;
    const edited = structuredClone(saved);
    edited.variants.fr.linked_properties = ["Title"];
    expect(changes(saved, edited)).toEqual([{ kind: "links", lang: "fr" }]);
  });
});
