import { describe, expect, it } from "vitest";

import type { Profile } from "./api";
import {
  fieldCount,
  fileStem,
  isChoice,
  newRow,
  parseOptions,
  templateExtension,
  toFields,
  toProfile,
  toRows,
} from "./profiles";

const profile: Profile = {
  id: "corp",
  name: "Corporate",
  template: "template.docx",
  output_name: "{title}-V{version}",
  fields: {
    title: { target: "text:TITRE", required: true, label: "Titre" },
    version: { target: "text:x.yz", format: "x.yz", source: "rev" },
    access: { target: "choice:Access", default: "Internal", options: ["Internal", "Public"] },
    status: { disabled: true },
  },
  body: { start: "marker" },
  version_table: { order: "oldest-first" },
  styles: { quote: "My Quote" },
  options: { date_format: "dd/MM/yyyy" },
};

describe("field count", () => {
  it("does not count the disabled fields", () => {
    expect(fieldCount(profile)).toBe(3);
    expect(fieldCount({ fields: {} })).toBe(0);
  });
});

describe("id proposal", () => {
  it("starts from the file name without its extension", () => {
    expect(fileStem("/docs/Company Template.dotx")).toBe("Company Template");
    expect(fileStem("C:\\docs\\report.v2.docx")).toBe("report.v2");
    expect(fileStem("/docs/.hidden")).toBe(".hidden");
  });

  it("reads the template extension", () => {
    expect(templateExtension("template.dotx")).toBe("dotx");
    expect(templateExtension("template.docx")).toBe("docx");
  });
});

describe("mapping rows", () => {
  it("show the state, and keep the field order", () => {
    const rows = toRows(profile);
    expect(rows.map((row) => [row.key, row.state])).toEqual([
      ["title", "required"],
      ["version", "optional"],
      ["access", "optional"],
      ["status", "disabled"],
    ]);
    expect(rows[2].options).toBe("Internal\nPublic");
  });

  it("give the same fields back when nothing is edited", () => {
    const result = toFields(toRows(profile));
    expect(result).toEqual({ fields: profile.fields });
    if ("fields" in result) expect(Object.keys(result.fields)).toEqual(Object.keys(profile.fields));
  });

  it("apply the edits and keep what the row does not show", () => {
    const rows = toRows(profile);
    rows[1].state = "required";
    rows[1].format = " ";
    rows[3].state = "optional";
    rows[3].target = "prop:Status";
    rows[2].options = "Internal\n\n Public \nSecret";
    const result = toFields(rows);
    expect(result).toEqual({
      fields: {
        title: { target: "text:TITRE", required: true, label: "Titre" },
        version: { target: "text:x.yz", required: true, source: "rev" },
        access: {
          target: "choice:Access",
          default: "Internal",
          options: ["Internal", "Public", "Secret"],
        },
        status: { target: "prop:Status" },
      },
    });
  });

  it("add and delete fields", () => {
    const rows = toRows(profile).filter((row) => row.key !== "status");
    rows.push({ ...newRow(), key: "owner", target: "prop:Owner" });
    const result = toFields(rows);
    expect("fields" in result && Object.keys(result.fields)).toEqual([
      "title",
      "version",
      "access",
      "owner",
    ]);
  });

  it("refuse an empty or a duplicate key", () => {
    const rows = toRows(profile);
    expect(toFields([...rows, newRow()])).toEqual({ key: "mapping.errorEmptyKey", params: {} });
    expect(toFields([...rows, { ...newRow(), key: " title " }])).toEqual({
      key: "mapping.errorDuplicateKey",
      params: { key: "title" },
    });
  });

  it("keep the options of a field that is not a choice", () => {
    const rows = toRows({ fields: { x: { target: "cc:x", options: ["A"] } } });
    expect(toFields(rows)).toEqual({ fields: { x: { target: "cc:x", options: ["A"] } } });
    expect(isChoice(" choice:Level")).toBe(true);
    expect(isChoice("cc:choice")).toBe(false);
    expect(parseOptions("a\n\n b ")).toEqual(["a", "b"]);
  });
});

describe("edited profile", () => {
  it("keeps the template, body start, version table, styles and options", () => {
    const result = toProfile(profile, {
      id: "corp-2",
      name: " Renamed ",
      outputName: "",
      rows: toRows(profile),
    });
    expect("profile" in result).toBe(true);
    if (!("profile" in result)) return;
    expect(result.profile).toEqual({
      ...profile,
      id: "corp-2",
      name: "Renamed",
      output_name: undefined,
    });
    expect("output_name" in result.profile).toBe(false);
    expect(result.profile.template).toBe("template.docx");
  });

  it("sets the output name pattern", () => {
    const result = toProfile(profile, { id: "corp", name: "C", outputName: "{title}", rows: [] });
    expect("profile" in result && result.profile.output_name).toBe("{title}");
  });

  it("reports a row error", () => {
    const result = toProfile(profile, { id: "corp", name: "C", outputName: "", rows: [newRow()] });
    expect(result).toEqual({ key: "mapping.errorEmptyKey", params: {} });
  });
});
