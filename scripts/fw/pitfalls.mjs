import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

// Links each pitfall ID of docs/pitfalls to evidence named in docs/pitfalls/evidence.json.
// A fixture folder name only proves a name match. Coverage needs a test that exists and runs,
// or a dated manual check that has not expired.

const idPattern = /^[A-Z]{3}-\d{2,3}[a-z]?$/;
const isoDate = /^\d{4}-\d{2}-\d{2}$/;
const evidenceFile = "docs/pitfalls/evidence.json";

/** Read every pitfall row: active, moved to another ID, or retired. */
export function inventory(root) {
  const dir = join(root, "docs/pitfalls");
  const rows = new Map();
  for (const name of readdirSync(dir).filter(n => /^[A-Z]{3}(?:-\d{2,3})?\.md$/.test(n)).sort()) {
    for (const line of readFileSync(join(dir, name), "utf8").split("\n")) {
      const cells = line.split("|").map(cell => cell.trim());
      if (cells.length < 5 || !idPattern.test(cells[1])) continue;
      const moved = /^Moved to ([A-Z]{3}-\d{2,3}[a-z]?)/.exec(cells[4]);
      const status = moved ? "moved" : /^Retired\b/.test(cells[4]) ? "retired" : "active";
      rows.set(cells[1], { id: cells[1], status, movedTo: moved?.[1], file: "docs/pitfalls/" + name });
    }
  }
  return rows;
}

/** Fixture folder names that start with an ID. This is a name match, never coverage. */
export function fixtureNames(root) {
  const base = join(root, "tests/fixtures");
  const found = new Map();
  if (!existsSync(base)) return found;
  for (const category of readdirSync(base, { withFileTypes: true }).filter(e => e.isDirectory())) {
    for (const entry of readdirSync(join(base, category.name), { withFileTypes: true })) {
      const id = /^([A-Z]{3}-\d{2,3}[a-z]?)-/.exec(entry.name)?.[1];
      if (id && entry.isDirectory()) found.set(id, [...(found.get(id) ?? []), entry.name]);
    }
  }
  return found;
}

/**
 * Discover the tests of one source file: Rust `#[test]` functions and quoted `test(...)` or
 * `it(...)` titles. An ignored test or a Rust body printing `skipped:` is reported as skipped.
 */
export function discoverTests(source) {
  const tests = new Map();
  const lines = source.split("\n");
  let marked = false;
  let ignored = false;
  let last;
  for (const line of lines) {
    if (/^\s*#\[(?:[\w:]*::)?test\b/.test(line)) marked = true;
    else if (/^\s*#\[ignore\b/.test(line)) ignored = true;
    const rust = /^\s*(?:pub(?:\([^)]*\))? )?(?:async )?fn (\w+)/.exec(line);
    if (rust) {
      if (marked) tests.set(rust[1], { skipped: ignored });
      last = marked ? tests.get(rust[1]) : undefined;
      marked = ignored = false;
      continue;
    }
    const script = /\b(?:test|it)(\.skip|\.todo)?\(\s*(["'`])(.+?)\2/.exec(line);
    if (script) tests.set(script[3], { skipped: Boolean(script[1]) });
    if (last && /skipped: /.test(line)) last.skipped = true;
  }
  return tests;
}

function problem(list, id, text) {
  list.push(id + ": " + text);
}

/** Check one evidence entry, return which kinds of evidence hold up. */
function checkEntry(root, id, entry, today, errors, warnings, cache) {
  const held = { tests: 0, skipped: 0, manual: 0 };
  for (const { file, name } of entry.tests ?? []) {
    if (typeof file !== "string" || typeof name !== "string") {
      problem(errors, id, "a test needs a file and a name");
      continue;
    }
    if (!cache.has(file)) {
      cache.set(file, existsSync(join(root, file)) ? discoverTests(readFileSync(join(root, file), "utf8")) : null);
    }
    const tests = cache.get(file);
    if (!tests) problem(errors, id, "test file " + file + " does not exist");
    else if (!tests.has(name)) {
      problem(errors, id, "name mismatch: " + file + " has no test named " + name +
        (tests.size ? " (it has " + tests.size + " tests)" : ""));
    } else if (tests.get(name).skipped) {
      problem(warnings, id, "skipped test " + name + " in " + file + " is not counted as evidence");
      held.skipped++;
    } else held.tests++;
  }
  for (const check of entry.manual ?? []) {
    if (!isoDate.test(check.date ?? "") || typeof check.note !== "string" || !check.note.trim()) {
      problem(errors, id, "a manual check needs an ISO date and a note");
    } else if (check.date > today) problem(errors, id, "manual check dated in the future: " + check.date);
    else if (check.until !== undefined && (!isoDate.test(check.until) || check.until < today)) {
      problem(errors, id, "manual check of " + check.date + " expired on " + check.until);
    } else held.manual++;
  }
  return held;
}

/**
 * Check the evidence index against the pitfall rows. Errors fail the check. Warnings and the
 * advisory counts describe the historical inventory that has no evidence yet.
 */
export function checkEvidence(root, today = new Date().toISOString().slice(0, 10)) {
  const errors = [];
  const warnings = [];
  const rows = inventory(root);
  const fixtures = fixtureNames(root);
  const index = JSON.parse(readFileSync(join(root, evidenceFile), "utf8"));
  const baseline = new Set(index.baseline ?? []);
  const exceptions = index.exceptions ?? {};
  const cache = new Map();
  const classes = { test: 0, manual: 0, "skipped only": 0, "fixture name only": 0, unknown: 0 };
  const status = { active: 0, moved: 0, retired: 0 };
  const advisory = [];

  for (const id of [...baseline, ...Object.keys(index.evidence ?? {}), ...Object.keys(exceptions)]) {
    if (!rows.has(id)) problem(errors, id, "unresolved ID: no row in docs/pitfalls");
  }
  for (const [id, row] of rows) {
    status[row.status]++;
    const entry = index.evidence?.[id];
    const held = entry ? checkEntry(root, id, entry, today, errors, warnings, cache) : { tests: 0, skipped: 0, manual: 0 };
    if (row.status !== "active") {
      if (entry) problem(warnings, id, row.status + (row.movedTo ? " to " + row.movedTo : "") + ": move its evidence");
      continue;
    }
    const kind = held.tests ? "test" : held.manual ? "manual" : held.skipped ? "skipped only" :
      fixtures.has(id) ? "fixture name only" : "unknown";
    classes[kind]++;
    if (kind === "test" || kind === "manual") continue;
    const exception = exceptions[id];
    if (exception) {
      if (!isoDate.test(exception.until ?? "") || !exception.reason?.trim()) {
        problem(errors, id, "an exception needs a reason and an ISO until date");
      } else if (exception.until < today) problem(errors, id, "exception expired on " + exception.until);
    } else if (!baseline.has(id)) {
      problem(errors, id, "new ID without a passing test or a dated manual check (" + kind + ")");
    } else advisory.push(id);
  }
  return { errors, warnings, report: { status, classes, advisory: advisory.length, fixtures: [...fixtures.keys()].filter(id => rows.get(id)?.status === "active").length } };
}

/** Summary lines, including how the index compares with the SPEC §15 fixture requirement. */
export function summary({ report: { status, classes, advisory, fixtures } }) {
  const active = status.active;
  return [
    "Pitfall IDs: " + active + " active, " + status.moved + " moved, " + status.retired + " retired.",
    "Evidence of active IDs: " + Object.entries(classes).map(([k, n]) => n + " " + k).join(", ") + ".",
    "Historical advisory: " + advisory + " active IDs have no test or manual check yet.",
    "SPEC §15 asks one fixture per ID; fixture folder names match " + fixtures + " of " + active + " active IDs (a name match, not coverage).",
  ];
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const result = checkEvidence(process.cwd());
  for (const line of summary(result)) console.log(line);
  for (const line of result.warnings) console.log("warning " + line);
  for (const line of result.errors) console.error("error " + line);
  process.exitCode = result.errors.length ? 1 : 0;
}
