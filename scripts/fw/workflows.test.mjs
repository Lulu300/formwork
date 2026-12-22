import assert from "node:assert/strict";
import { test } from "node:test";
import { workflowFixtures } from "./script-checks.mjs";

const { workflow } = workflowFixtures();
const ci = workflow("ci");
const linux = workflow("linux");
const windows = workflow("windows");
const full = "github.event_name != 'workflow_dispatch' || github.event.inputs.jobs == 'linux'";

// Check the actual trigger and suite steps. No path or history classifier is allowed
// to skip even a prose-only event while cancellation can hide earlier changes.
test("push and PR run all suites with one supported Linux app and independent engine checks", () => {
  assert.ok(ci.includes('on:\n  push:\n    branches: [main, "release/**"]\n  pull_request:\n  workflow_dispatch:'));
  assert.ok(windows.includes("on:\n  pull_request:\n  workflow_dispatch:"));
  assert.ok(linux.includes("on:\n  workflow_dispatch:"));
  assert.doesNotMatch(linux, /^  (push|pull_request):/m);
  const jobs = Object.fromEntries(ci.split("\njobs:\n")[1].split(/\n(?=  \w+:\n)/).map(job => {
    const [name, ...lines] = job.split("\n");
    return [name.trim().slice(0, -1), lines.join("\n")];
  }));
  assert.deepEqual(Object.keys(jobs).sort(), ["app", "cli", "dependencies", "linux", "msrv", "tooling"]);
  for (const name of ["tooling", "cli", "dependencies", "msrv"]) {
    assert.ok(jobs[name].startsWith("    if: " + full + "\n"));
  }
  for (const name of ["linux", "app"]) {
    assert.match(jobs[name], /^    if: >-\n      github.event_name != 'workflow_dispatch'\n      \|\| contains\(fromJSON\('\["lint", "linux"\]'\), github.event.inputs.jobs\)/);
  }
  for (const name of ["tooling", "cli"]) assert.ok(jobs[name].includes("- run: ./fw ci " + name));
  assert.match(jobs.tooling, /checkout@v4\n        with:\n          fetch-depth: 0\n/);
  for (const [name, suite] of [["linux", "rust"], ["app", "app"]]) {
    assert.ok(jobs[name].includes("- if: " + full + "\n        run: ./fw ci " + suite));
  }
  for (const app of [jobs.app, linux]) {
    assert.match(app, /formwork-ci:[\d.-]+-22\.04/);
    assert.doesNotMatch(app, /touch app\/build/);
  }
  for (const file of [ci, linux]) assert.equal(file.match(/\.\/fw ci app\b/g)?.length, 1);
  for (const command of ["libreoffice-check.sh", "schema-check.sh", "pdf-check.sh", "--example perf",
    "--test libreoffice", "corpus::"]) assert.ok(jobs.linux.includes(command));
  assert.match(jobs.dependencies, /cargo deny --workspace check advisories licenses[\s\S]+notices\.mjs --check/);
  assert.match(jobs.msrv, /cargo \+[\d.]+ check/);
});

test("manual runs share the runner and retain separate lint, tests and packaging selections", () => {
  for (const file of [ci, linux, windows]) {
    assert.match(file, /^  group: .*formwork-home-server/m);
    assert.doesNotMatch(file, /paths(-ignore)?:/);
  }
  assert.match(ci, /options: \[linux, lint\]/);
  assert.match(linux, /package:\n    if: github.event_name == 'workflow_dispatch'/);
  assert.match(windows, /options: \[all, lint, tests, package\]/);
  assert.match(windows, /github.event_name == 'pull_request'[\s\S]*\["all", "lint", "tests"\]/);
  assert.match(windows, /needs: windows[\s\S]*!cancelled\(\)[\s\S]*\["all", "package"\]/);
});
