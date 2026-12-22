import { describe, expect, it } from "vitest";

import type { ProfileFamily } from "./api/profile";
import { NO_ORGANIZATION, filterByOrganization, organizationCounts } from "./organization";

function family(id: string, organization?: string): ProfileFamily {
  return { id, name: id, organization, default_lang: "fr", variants: {} };
}

const profiles = [
  family("audit", "Acme"),
  family("tech", "ACMÉ"),
  family("note", "Interne"),
  family("loose"),
  family("blank", "  "),
  family("default"),
];
const ids = (list: ProfileFamily[]) => list.map((profile) => profile.id);

describe("organization filter (D23)", () => {
  it("keeps every profile without a filter", () => {
    expect(filterByOrganization(profiles, null)).toEqual(profiles);
  });

  it("keeps the organization chosen, ignoring case and accents, and the built-in default", () => {
    expect(ids(filterByOrganization(profiles, "acme"))).toEqual(["audit", "tech", "default"]);
  });

  it("keeps the profiles without an organization", () => {
    expect(ids(filterByOrganization(profiles, NO_ORGANIZATION))).toEqual(["loose", "blank", "default"]);
  });

  it("keeps a profile of another organization that the file names", () => {
    expect(ids(filterByOrganization(profiles, "Interne", ["audit"]))).toEqual(["audit", "note", "default"]);
  });
});

describe("organization menu", () => {
  it("counts the profiles of each organization, then those without one", () => {
    expect(organizationCounts(profiles)).toEqual([
      { name: "Acme", count: 2 },
      { name: "Interne", count: 1 },
      { name: null, count: 3 },
    ]);
    expect(organizationCounts([family("audit", "Acme")])).toEqual([{ name: "Acme", count: 1 }]);
  });
});
