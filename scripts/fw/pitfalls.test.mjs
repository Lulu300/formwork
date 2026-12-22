import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { checkEvidence, discoverTests, inventory, summary } from "./pitfalls.mjs";

const today = "2026-12-16";
const rows = [
  "| AAA-01 | → | A new rule. | Done. |",
  "| AAA-02 | → | An old rule. | Done. |",
  "| AAA-03 | → | Gone. | Moved to AAA-01. |",
  "| AAA-04 | → | Gone. | Retired. |",
  "| AAA-05 | → | Has a fixture only. | Done. |",
].join("\n");
const rust = [
  "#[test]", "fn runs() {}", "",
  "/// docs", "#[test]", "#[ignore]", "fn waits() {}", "",
  "#[test]", "fn may_skip() {", '    eprintln!("skipped: no engine");', "}", "",
  "fn helper() {}",
].join("\n");

/** A synthetic checkout with pitfall rows, a fixture folder and an evidence index. */
function repo(index, files = {}) {
  const root = mkdtempSync(join(tmpdir(), "formwork-pitfalls-"));
  const all = {
    "docs/pitfalls/AAA.md": "| ID | Dir | Pitfall | Rule |\n|---|---|---|---|\n" + rows + "\n",
    "docs/pitfalls/evidence.json": JSON.stringify(index),
    "tests/fixtures/aaa/AAA-05-name/input.md": "x",
    "src/t.rs": rust,
    ...files,
  };
  for (const [path, text] of Object.entries(all)) {
    mkdirSync(dirname(join(root, path)), { recursive: true });
    writeFileSync(join(root, path), text);
  }
  return root;
}

function run(index, files) {
  const root = repo(index, files);
  try {
    return checkEvidence(root, today);
  } finally {
    rmSync(root, { recursive: true });
  }
}

test("inventory separates active, moved and retired rows", () => {
  const root = repo({}, { "docs/pitfalls/AAA-06.md": "| AAA-06 | → | On the next page. | Done. |\n" });
  try {
    const found = inventory(root);
    assert.deepEqual([...found.values()].map(r => r.status), ["active", "active", "active", "moved", "retired", "active"]);
    assert.equal(found.get("AAA-03").movedTo, "AAA-01");
    assert.equal(found.get("AAA-06").file, "docs/pitfalls/AAA-06.md");
  } finally {
    rmSync(root, { recursive: true });
  }
});

test("test discovery tells runnable, ignored and self-skipping tests from helpers", () => {
  const tests = discoverTests(rust + '\ntest("a title", () => {});\ntest.skip("later", () => {});');
  assert.deepEqual([...tests], [
    ["runs", { skipped: false }], ["waits", { skipped: true }], ["may_skip", { skipped: true }],
    ["a title", { skipped: false }], ["later", { skipped: true }],
  ]);
});

test("a valid manual-only example and a passing test satisfy a new ID", () => {
  const baseline = ["AAA-02", "AAA-05"];
  const manual = { date: "2026-12-01", note: "Opened the output in Word on the VM.", until: "2027-06-01" };
  const result = run({ baseline, evidence: { "AAA-01": { manual: [manual] }, "AAA-02": { tests: [{ file: "src/t.rs", name: "runs" }] } } });
  assert.deepEqual(result.errors, []);
  assert.deepEqual(result.report.classes, { test: 1, manual: 1, "skipped only": 0, "fixture name only": 1, unknown: 0 });
  assert.equal(result.report.advisory, 1);
  assert.match(summary(result).join("\n"), /match 1 of 3 active/);
});

test("invalid references are explained", () => {
  const result = run({
    baseline: ["AAA-02", "ZZZ-99"],
    exceptions: { "AAA-01": { reason: "Waiting for a fixture.", until: "2026-12-01" } },
    evidence: {
      "AAA-02": { tests: [{ file: "src/t.rs", name: "missing" }, { file: "src/none.rs", name: "runs" }] },
      "AAA-05": { manual: [{ date: "2026-01-01", note: "Old.", until: "2026-06-01" }, { date: "2027-01-01", note: "Future." }, { date: "yesterday" }] },
      "AAA-04": { tests: [{ file: "src/t.rs", name: "waits" }, { file: "src/t.rs", name: "may_skip" }] },
      "QQQ-01": {},
    },
  });
  const text = result.errors.join("\n");
  assert.match(text, /ZZZ-99: unresolved ID/);
  assert.match(text, /QQQ-01: unresolved ID/);
  assert.match(text, /AAA-02: name mismatch: src\/t\.rs has no test named missing/);
  assert.match(text, /AAA-02: test file src\/none\.rs does not exist/);
  assert.match(text, /AAA-01: exception expired on 2026-12-01/);
  assert.match(text, /AAA-05: manual check of 2026-01-01 expired on 2026-06-01/);
  assert.match(text, /AAA-05: manual check dated in the future/);
  assert.match(text, /AAA-05: a manual check needs an ISO date and a note/);
  assert.equal(result.errors.length, 9, text);
  assert.match(result.warnings.join("\n"), /AAA-04: retired/);
  assert.match(result.warnings.join("\n"), /AAA-04: skipped test waits/);
});

test("a new ID without evidence is rejected even with a fixture name or a skipped test", () => {
  const result = run({ baseline: [], evidence: { "AAA-02": { tests: [{ file: "src/t.rs", name: "waits" }] } } });
  const text = result.errors.join("\n");
  assert.match(text, /AAA-01: new ID without a passing test or a dated manual check \(unknown\)/);
  assert.match(text, /AAA-02: new ID .*\(skipped only\)/);
  assert.match(text, /AAA-05: new ID .*\(fixture name only\)/);
});

test("the repository's evidence index passes", () => {
  const result = checkEvidence(process.cwd());
  assert.deepEqual(result.errors, []);
  assert.equal(result.report.classes.test >= 4, true);
});
