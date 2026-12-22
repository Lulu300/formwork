// The organization filter of the top bar (D23), without the UI: which profiles a chosen
// organization keeps, and the organizations its menu offers.

import type * as api from "./api/profile";
import { folded } from "./profiles/list";

/** The filter value for the profiles without an organization; `null` stands for all. */
export const NO_ORGANIZATION = "";

/** The built-in profile, listed whatever the filter. */
const BUILT_IN = "default";

/** The organization of a profile, `null` when it has none. */
function organizationOf(profile: api.ProfileFamily): string | null {
  const name = profile.organization?.trim();
  return name ? name : null;
}

/**
 * The profiles that `organization` keeps, in their order: all for `null`, those without an
 * organization for `NO_ORGANIZATION`, else those of that organization, ignoring case and
 * accents. `default` and the profiles `keep` names, such as the one a file names, stay.
 */
export function filterByOrganization(
  profiles: api.ProfileFamily[],
  organization: string | null,
  keep: string[] = [],
): api.ProfileFamily[] {
  if (organization === null) return profiles;
  const wanted = folded(organization);
  return profiles.filter((profile) => {
    if (profile.id === BUILT_IN || keep.includes(profile.id)) return true;
    const name = organizationOf(profile);
    return organization === NO_ORGANIZATION ? name === null : name !== null && folded(name) === wanted;
  });
}

/** One line of the organization menu: `name` is `null` for the profiles without one. */
export interface OrganizationCount {
  name: string | null;
  count: number;
}

/**
 * The organizations of the profiles with how many profiles each has, in alphabetical
 * order, then the profiles without one when there are some. Names that differ only by
 * case or accents count as one, written as the first profile writes it.
 */
export function organizationCounts(profiles: api.ProfileFamily[]): OrganizationCount[] {
  const counts = new Map<string, OrganizationCount>();
  let without = 0;
  for (const profile of profiles) {
    const name = organizationOf(profile);
    if (name === null) {
      without += 1;
      continue;
    }
    const entry = counts.get(folded(name)) ?? { name, count: 0 };
    entry.count += 1;
    counts.set(folded(name), entry);
  }
  const named = [...counts.values()].toSorted((a, b) =>
    (a.name ?? "").localeCompare(b.name ?? "", undefined, { sensitivity: "base" }),
  );
  return without > 0 ? [...named, { name: null, count: without }] : named;
}
