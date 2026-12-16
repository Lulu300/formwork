import { beforeEach, describe, expect, it, vi } from "vitest";

import * as api from "$lib/api";
import { inspectFile, namedStyles, startFrom, startFromHandedOver, takeStartFile } from "./inspect";

vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn() }));
vi.mock("$lib/api", async (original) => ({
  ...(await original<typeof import("$lib/api")>()),
  inspectTemplate: vi.fn(),
  templateLanguage: vi.fn(),
  templatePlaces: vi.fn(),
  saveProfile: vi.fn(),
  saveNewProfile: vi.fn(),
  replaceTemplate: vi.fn(),
}));

const variant = {
  id: "",
  name: "",
  fields: { title: { target: "cc:title" } },
  styles: { heading1: "Titre 1", body: "Texte normal" },
  options: {},
} as unknown as api.Profile;

const place: api.ProfilePlace = {
  target: "cc:title",
  kind: "control",
  part: "cover",
  text: "Title",
  occurrence: 1,
  label: "",
  proposed: true,
  used_by: ["title"],
};

describe("inspecting a template", () => {
  beforeEach(() => vi.clearAllMocks());

  it("reads the proposed fields, the language and the places of the file, and writes nothing", async () => {
    const warnings = [{ id: "TPL-16", message: "styles changed", location: null }];
    vi.mocked(api.inspectTemplate).mockResolvedValue({ value: variant, warnings });
    vi.mocked(api.templateLanguage).mockResolvedValue("fr");
    vi.mocked(api.templatePlaces).mockResolvedValue([place]);
    const found = await inspectFile("/tmp/model.docx");
    expect(found).toMatchObject({ file: "/tmp/model.docx", lang: "fr", places: [place], warnings });
    expect(api.inspectTemplate).toHaveBeenCalledWith("/tmp/model.docx");
    expect(api.templatePlaces).toHaveBeenCalledWith("/tmp/model.docx", variant.fields);
    expect(api.saveProfile).not.toHaveBeenCalled();
    expect(api.saveNewProfile).not.toHaveBeenCalled();
    expect(api.replaceTemplate).not.toHaveBeenCalled();
  });

  it("rejects with the command error when the file cannot be read", async () => {
    vi.mocked(api.inspectTemplate).mockRejectedValue({ message: "not a Word file" });
    vi.mocked(api.templateLanguage).mockResolvedValue("und");
    await expect(inspectFile("/tmp/bad.docx")).rejects.toMatchObject({ message: "not a Word file" });
    expect(api.templatePlaces).not.toHaveBeenCalled();
  });

  it("names the styles of the inspection in a list", () => {
    expect(namedStyles(variant)).toEqual([
      ["heading1", "Titre 1"],
      ["body", "Texte normal"],
    ]);
    expect(namedStyles({ ...variant, styles: undefined })).toEqual([]);
  });

  it("hands the same file over to the creation flow, once", () => {
    expect(takeStartFile()).toBeNull();
    startFrom("/tmp/model.docx");
    expect(takeStartFile()).toBe("/tmp/model.docx");
    expect(takeStartFile()).toBeNull();
  });

  it("starts a new profile from the handed-over file, and an installed one from nothing", async () => {
    const chooseTemplate = vi.fn(async () => {});
    startFrom("/tmp/model.docx");
    await startFromHandedOver({ isNew: true, chooseTemplate });
    expect(chooseTemplate).toHaveBeenCalledExactlyOnceWith("/tmp/model.docx");

    // Nothing handed over: nothing started.
    await startFromHandedOver({ isNew: true, chooseTemplate });
    expect(chooseTemplate).toHaveBeenCalledTimes(1);

    // An installed profile ignores the file, which is spent all the same.
    startFrom("/tmp/other.docx");
    await startFromHandedOver({ isNew: false, chooseTemplate });
    expect(chooseTemplate).toHaveBeenCalledTimes(1);
    expect(takeStartFile()).toBeNull();
  });
});
