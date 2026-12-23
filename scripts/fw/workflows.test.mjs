import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { allJobs } from "./changes.mjs";
import { commands } from "./checks.mjs";
import { workflowFixtures } from "./script-checks.mjs";

const { workflow } = workflowFixtures();
const ci = workflow("ci");
const linux = workflow("linux");
const macos = workflow("macos");
const windows = workflow("windows");
const manualLinux = "github.event_name != 'workflow_dispatch' || github.event.inputs.jobs == 'linux'";
const jobs = Object.fromEntries(ci.split("\njobs:\n")[1].split(/\n(?=  \w+:\n)/).map(job => {
  const [name, ...lines] = job.split("\n");
  return [name.trim().slice(0, -1), lines.join("\n")];
}));

test("ci.yml alone starts on pull requests, pushes and at night, without a path filter", () => {
  assert.match(ci, /^on:\n  push:\n    branches: \[main, "release\/\*\*"\]\n  pull_request:\n(?:  #.*\n)*  schedule:\n    - cron: "[\d *]+"\n  workflow_dispatch:$/m);
  assert.match(windows, /^on:\n  workflow_call:\n(?:    .*\n)+  workflow_dispatch:$/m);
  assert.ok(linux.includes("on:\n  workflow_dispatch:"));
  for (const file of [ci, linux, windows]) assert.doesNotMatch(file, /paths(-ignore)?:/);
  // A push to main that cancelled the run before it would leave that change untested.
  assert.match(ci, /^  cancel-in-progress: \$\{\{ github\.event_name == 'pull_request' \}\}$/m);
});

// A required check that is skipped counts as passed, so `gate` must always run and see every job.
test("the gate always runs and waits for every job, and each job obeys the selection", () => {
  assert.deepEqual(Object.keys(jobs).sort(), [...allJobs, "changes", "gate"].sort());
  assert.ok(jobs.gate.startsWith("    needs: [" + ["changes", ...allJobs].join(", ") + "]\n    if: always()\n    runs-on:"));
  assert.match(jobs.gate, /NEEDS: \$\{\{ toJSON\(needs\) \}\}\n        run: node scripts\/fw\/changes\.mjs gate$/m);
  assert.match(jobs.changes, /^    outputs:\n      jobs: \$\{\{ steps\.plan\.outputs\.jobs \}\}$/m);
  assert.match(jobs.changes, /fetch-depth: 0\n[\s\S]+id: plan\n[\s\S]+run: node scripts\/fw\/changes\.mjs plan$/m);
  for (const name of allJobs) {
    // `contains` looks for a substring.
    assert.deepEqual([...allJobs, "none"].filter(other => other.includes(name)), [name]);
    assert.ok(jobs[name].includes("contains(needs.changes.outputs.jobs, '" + name + "')"), name);
    if (name === "windows") continue;
    assert.ok(jobs[name].startsWith("    needs: changes\n    if: contains(needs.changes.outputs.jobs, '" + name + "')\n"), name);
  }
  assert.ok(jobs.windows.startsWith("    needs: [" + ["changes", ...allJobs.slice(0, -1)].join(", ") + "]\n    if: >-\n      always() && "));
  assert.match(jobs.windows, /&& !contains\(needs\.\*\.result, 'failure'\) && !contains\(needs\.\*\.result, 'cancelled'\)\n    uses: \.\/\.forgejo\/workflows\/windows\.yml$/m);
  // windows.yml proves its checks with a last step, which a failed step before it skips.
  assert.match(windows, /run: cargo test --locked -p formwork-app\n      - id: checked\n        if: github.event.inputs.jobs != 'lint'\n/);
  for (const file of [ci, windows]) assert.doesNotMatch(file, /continue-on-error/);
});

test("every workflow with its own Clippy steps runs the commands of checks.mjs, stricter for production code", () => {
  const clippy = suite => commands[suite].map(([command]) => command).filter(command => command.startsWith("cargo clippy"));
  for (const suite of ["rust", "app"]) {
    for (const lint of ["unreachable_pub", "clippy::unwrap_used"]) {
      assert.ok(clippy(suite).some(command => command.split(" -- ")[1].includes("-D " + lint)), suite + " without " + lint);
    }
  }
  for (const [file, suites] of [[ci, ["rust", "app"]], [windows, ["rust", "app"]], [macos, ["app"]]]) {
    const run = [...file.matchAll(/^ +(?:- run: )?(cargo clippy .*)$/gm)].map(m => m[1].replace("clippy --locked", "clippy"));
    assert.deepEqual(run, suites.flatMap(clippy).map(command => command.replace("clippy --locked", "clippy")));
  }
});

test("the jobs run every suite and check, and the supported Linux builds the app", () => {
  for (const suite of ["tooling", "scripts"]) assert.ok(jobs.tooling.includes("- run: ./fw ci " + suite));
  assert.match(jobs.tooling, /checkout@v4\n        with:\n          fetch-depth: 0\n/);
  for (const [name, suite] of [["linux", "rust"], ["app", "app"]]) {
    assert.ok(jobs[name].includes("- if: " + manualLinux + "\n        run: ./fw ci " + suite));
  }
  for (const text of [jobs.app, linux]) assert.match(text, /formwork-ci:[\d.-]+-22\.04/);
  assert.equal((ci + linux).match(/\.\/fw ci app\b/g)?.length, 1);
  for (const command of ["libreoffice-check.sh", "schema-check.sh", "pdf-check.sh", "--example perf"]) assert.ok(jobs.linux.includes(command));
  // The CLI built alone, with its own features, makes the corpus.
  assert.match(jobs.linux, /run: scripts\/convert-fixtures\.sh --corpus "\$FORMWORK_CORPUS"$/m);
  assert.match(readFileSync(join(import.meta.dirname, "../convert-fixtures.sh"), "utf8"),
    /^    cargo build --quiet --profile "\$profile" -p formwork /m);
  assert.match(jobs.dependencies, /cargo deny --workspace check advisories licenses[\s\S]+notices\.mjs --check/);
  assert.match(jobs.msrv, /cargo \+[\d.]+ check/);
});

test("only full runs of main fill the Rust cache, under the image of their job", () => {
  const cached = Object.keys(jobs).filter(name => jobs[name].includes("rust-cache@"));
  assert.deepEqual(cached, ["linux", "app"]);
  for (const name of cached) {
    const image = /formwork-ci:(\S+)$/m.exec(jobs[name])[1];
    assert.match(jobs[name], /uses: Swatinem\/rust-cache@[0-9a-f]{40} # v/);
    assert.ok(jobs[name].includes("\n          prefix-key: formwork-" + image + "\n"), name);
    // A manual lint run would leave an incomplete cache under the same key.
    assert.ok(jobs[name].includes("\n          save-if: ${{ github.ref == 'refs/heads/main' && github.event.inputs.jobs != 'lint' }}\n"), name);
  }
});

test("the Windows job takes the kept target folder before it builds, and releases it only after its last check", () => {
  const [checks, installer] = windows.split("\n  windows:\n")[1].split("\n  package:\n");
  const step = action => "        if: github.event.inputs.jobs != 'lint'\n        run: ./scripts/windows-target.ps1 " + action + "\n";
  assert.ok(checks.indexOf(step("take")) > 0);
  assert.ok(checks.indexOf(step("take")) < checks.search(/run: cargo /));
  assert.ok(checks.indexOf(step("release")) > checks.indexOf("'checked=true'"));
  assert.doesNotMatch(installer, /windows-target/);
});

test("manual runs share the runner and retain separate lint, tests and packaging selections", () => {
  for (const file of [ci, linux, windows]) assert.match(file, /^  group: .*formwork-home-server/m);
  assert.match(ci, /options: \[linux, lint\]/);
  assert.match(linux, /^jobs:\n  package:\n/m);
  assert.match(windows, /options: \[all, lint, tests, package\]/);
  assert.match(windows, /  windows:\n    if: >-\n      github.event_name != 'workflow_dispatch'\n.*\["all", "lint", "tests"\]/);
  assert.match(windows, /needs: windows[\s\S]*!cancelled\(\)[\s\S]*github.event_name == 'workflow_dispatch'\n.*\["all", "package"\]/);
});
