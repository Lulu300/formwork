const fields = ["id", "branch", "dependsOn", "spec", "pitfalls", "owns"];
const phaseFile = "docs/work/phase.json";
const phaseFields = ["phase", "schedule", "packages"];
const idPattern = /^(?:WP-\d{3}|FIX-\d{2,3}|CHECK-\d{3})[a-z]?$/;

// WP-159b becomes wp/159b, FIX-73 becomes fix/73 and CHECK-167 becomes check/167.
const branchPrefix = id => id.toLowerCase().replace("-", "/");

function validatePattern(pattern) {
  const parts = pattern.split("/");
  if (/[\\:?\[\]{}\x00-\x1f]/.test(pattern) ||
      parts.some(part => !part || /^(?:\.|\.\.|\.git|samples)$/i.test(part) ||
        (part.includes("**") && part !== "**")) ||
      parts.at(-1) === "**") {
    throw new Error("Invalid ownership pattern: " + JSON.stringify(pattern));
  }
}

function parseBrief(id, text) {
  const [goal, ownership, decisions, acceptance, extra] = text.trim().split(/^## /m);
  const block = /^Owns and dependencies\s+```json\n([\s\S]+)\n```\s*$/.exec(ownership);
  if (!idPattern.test(id) || !goal.startsWith("# " + id + " ") ||
      !block || text.match(/^```json/gm)?.length !== 1 || extra !== undefined ||
      !decisions?.startsWith("User decisions\n") || !acceptance?.startsWith("Acceptance\n")) {
    throw new Error(id + ": expected one JSON header, User decisions and Acceptance");
  }
  for (const quote of decisions.split("\n").slice(1).filter(Boolean)) {
    if (!/^- \d{4}-\d\d-\d\d: ".+"$/.test(quote)) {
      throw new Error(id + ": expected a dated quote");
    }
  }

  const header = JSON.parse(block[1]);
  // JSON.parse keeps the last duplicate. This schema has only top-level keys.
  const keys = block[1].match(/"(?:[^"\\]|\\.)*"\s*:/g);
  if (header?.id !== id || keys?.length !== fields.length ||
      Object.keys(header).some(key => !fields.includes(key)) ||
      typeof header.branch !== "string" ||
      !new RegExp("^" + branchPrefix(id) + "-[a-z0-9]+(?:-[a-z0-9]+)*$").test(header.branch)) {
    throw new Error(id + ": invalid id, branch or unknown field");
  }
  for (const field of fields.slice(2)) {
    const values = header[field];
    if (!Array.isArray(values) || values.some(v => typeof v !== "string" || !v.trim()) ||
        new Set(values).size !== values.length) {
      throw new Error(id + ": invalid " + field);
    }
  }
  if (!header.owns.length || header.spec.some(s => !/^§\d+(?:\.\d+)*$/.test(s)) ||
      header.pitfalls.some(p => !/^[A-Z]+-\d+$/.test(p))) {
    throw new Error(id + ": invalid scope or reference");
  }
  header.owns.forEach(validatePattern);
  if (header.owns.some(p => p.split("/").at(-1) === "Cargo.toml") &&
      !header.owns.includes("Cargo.lock")) {
    header.owns.push("Cargo.lock");
  }
  return { ...header, goal: goal.trim(), decisions: decisions.trim(), acceptance };
}

/** Read the active phase and its package list. Any missing or malformed field fails closed. */
export function loadPhase(read) {
  let value;
  try {
    value = JSON.parse(read(phaseFile));
  } catch (error) {
    throw new Error("Missing or malformed " + phaseFile + ": " + error.message.split("\n")[0]);
  }
  const { phase, schedule, packages } = value ?? {};
  if (typeof value !== "object" || Object.keys(value).length !== phaseFields.length ||
      phaseFields.some(key => !Object.hasOwn(value, key)) ||
      typeof phase !== "string" || !/^\d+(?:\.\d+)*$/.test(phase) ||
      typeof schedule !== "string" || !schedule.trim() ||
      !Array.isArray(packages) || packages.some(id => typeof id !== "string" || !idPattern.test(id))) {
    throw new Error("Invalid " + phaseFile + ": expected phase, schedule and package IDs");
  }
  if (!packages.length) throw new Error(phaseFile + " lists no packages");
  if (new Set(packages).size !== packages.length) throw new Error(phaseFile + " repeats a package ID");
  return { phase, schedule, packages };
}

/**
 * Load the briefs of the phase's listed packages and validate their dependency graph.
 * A listed package without a readable, valid brief fails closed. Other briefs are never read.
 */
export function loadBriefs(read) {
  const { phase, schedule, packages } = loadPhase(read);
  const briefs = new Map();
  for (const id of packages) {
    let text;
    try {
      text = read("docs/work/" + id + ".md");
    } catch (error) {
      throw new Error("Listed package has no brief: " + id);
    }
    briefs.set(id, parseBrief(id, text));
  }
  const done = new Set();
  const visiting = new Set();
  function visit(id) {
    if (done.has(id)) return;
    if (visiting.has(id)) throw new Error("Dependency cycle at " + id);
    if (!briefs.has(id)) throw new Error("Unknown dependency: " + id);
    visiting.add(id);
    for (const dependency of briefs.get(id).dependsOn) visit(dependency);
    visiting.delete(id);
    done.add(id);
  }
  for (const id of briefs.keys()) visit(id);
  return { phase, schedule, packages, briefs };
}

function sourceLine(path, lines, id, matches) {
  const numbers = lines.flatMap((line, i) => matches(line) ? [i] : []);
  if (numbers.length !== 1) throw new Error(path + ": cannot uniquely resolve " + id);
  const [i] = numbers;
  return path + ":" + (i + 1) + " " + lines[i];
}

/** Resolve only the requested section headings and pitfall rows in the base tree. */
export function references({ spec, pitfalls }, read) {
  const sources = [];
  if (spec.length) {
    const index = "docs/spec/README.md";
    const files = new Map();
    for (const line of read(index).split("\n")) {
      const row = /^\| (.+?) \| \[.+?\]\(([\w-]+\.md)\) \|$/.exec(line);
      if (!row) continue;
      for (const section of row[1].match(/§\d+(?:\.\d+)*/g) ?? []) {
        files.set(section, "docs/spec/" + row[2]);
      }
    }
    for (const section of spec) {
      const path = files.get(section) ?? index;
      sources.push(section + " " + sourceLine(path, read(path).split("\n"), section,
        line => /^#+ (\d+(?:\.\d+)*)\.? /.exec(line)?.[1] === section.slice(1)));
    }
  }
  for (const id of pitfalls) {
    const path = "docs/pitfalls/" + id.split("-")[0] + ".md";
    sources.push(sourceLine(path, read(path).split("\n"), id,
      line => line.split("|")[1]?.trim() === id && line.startsWith("|")));
  }
  return sources;
}

/** Present the approved instructions without replaying the JSON block. */
export function context(brief, sources) {
  const { goal, branch, dependsOn, owns, decisions, acceptance } = brief;
  return [
    goal,
    "Branch " + branch + "\nDepends on " + (dependsOn.join(", ") || "none"),
    "## Owns\n" + owns.map(path => "- " + path).join("\n"),
    "## Sources\n" + (sources.join("\n") || "None"),
    "## " + decisions,
    "## " + acceptance,
  ].join("\n\n");
}
